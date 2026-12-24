//! Resolves and stores Music Index service bases (ADR 0130).

#![warn(clippy::pedantic)]

use std::fmt;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, TimeDelta, Utc};
use musicindex_node::{
    check_base, node_services, service_list_url, AddressError, ListResponse, Overrides, Service,
    ServiceListError, Services, ServicesError, DEFAULT_NODE,
};
use serde::{Deserialize, Serialize};

use crate::config::{ConfigField, MusicIndexEndpoint};

pub(crate) const READ_INTERVAL: TimeDelta = TimeDelta::hours(24);

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct NodeSettings {
    pub(crate) node: String,
    #[serde(with = "StoredOverrides")]
    pub(crate) overrides: Overrides,
}

impl Default for NodeSettings {
    fn default() -> Self {
        Self {
            node: DEFAULT_NODE.to_owned(),
            overrides: Overrides::default(),
        }
    }
}

impl NodeSettings {
    pub(crate) fn from_values([node, index, image_cache, relay]: [String; 4]) -> Self {
        let value = |text: String| optional_override(&text).is_some().then_some(text);
        Self {
            node,
            overrides: Overrides {
                index: value(index),
                image_cache: value(image_cache),
                lyrics: None,
                relay: value(relay),
            },
        }
    }

    pub(crate) fn field_values(&self) -> [String; 4] {
        [
            self.node.clone(),
            self.overrides.index.clone().unwrap_or_default(),
            self.overrides.image_cache.clone().unwrap_or_default(),
            self.overrides.relay.clone().unwrap_or_default(),
        ]
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Overrides")]
struct StoredOverrides {
    index: Option<String>,
    image_cache: Option<String>,
    #[serde(skip)]
    lyrics: Option<String>,
    #[serde(default)]
    relay: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Services")]
struct StoredServices {
    index: String,
    image_cache: Option<String>,
    lyrics: Option<String>,
    #[serde(default, getter = "StoredServices::relay")]
    relay: Option<String>,
}

impl StoredServices {
    #[expect(
        clippy::unnecessary_wraps,
        reason = "The stored format permits older files with no relay value."
    )]
    fn relay(services: &Services) -> Option<String> {
        Some(services.relay.clone())
    }
}

impl From<StoredServices> for Services {
    fn from(stored: StoredServices) -> Self {
        Self {
            relay: stored.relay.unwrap_or_else(|| stored.index.clone()),
            index: stored.index,
            image_cache: stored.image_cache,
            lyrics: stored.lyrics,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredBases {
    pub(crate) settings: NodeSettings,
    #[serde(with = "StoredServices")]
    pub(crate) services: Services,
    pub(crate) read_at: DateTime<Utc>,
}

impl StoredBases {
    pub(crate) fn next_read(&self) -> Option<DateTime<Utc>> {
        self.read_at.checked_add_signed(READ_INTERVAL)
    }

    pub(crate) fn is_due(&self, now: DateTime<Utc>) -> bool {
        self.next_read().is_none_or(|next_read| now >= next_read)
    }

    fn matches(&self, settings: &NodeSettings) -> bool {
        self.settings.node.trim_end_matches('/') == settings.node.trim_end_matches('/')
            && self.settings.overrides == settings.overrides
    }

    pub(crate) fn endpoint(&self) -> MusicIndexEndpoint {
        MusicIndexEndpoint::from_field(Ok(self.services.index.clone()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum NodeError {
    Scheme(Option<Service>),
    Form(Option<Service>),
    NotPrivate(Option<Service>),
    ListRequest {
        node: String,
        detail: String,
    },
    ListJson(String),
    ListVersion(String),
    ListIndex(String),
    ListBase {
        node: String,
        service: Service,
    },
    CapabilitiesRequest {
        index: String,
        detail: String,
        index_override: bool,
    },
    CapabilitiesStatus {
        index: String,
        status: u16,
        index_override: bool,
    },
}

impl NodeError {
    pub(crate) fn address(error: AddressError, service: Option<Service>) -> Self {
        match error {
            AddressError::Scheme => Self::Scheme(service),
            AddressError::Form => Self::Form(service),
            AddressError::NotPrivate => Self::NotPrivate(service),
        }
    }

    pub(crate) fn address_line(error: AddressError) -> &'static str {
        match error {
            AddressError::Scheme => "The address must start with https://.",
            AddressError::Form => "This is not a valid web address.",
            AddressError::NotPrivate => {
                "An http address must use a private IP address, for example http://192.168.1.20:8008."
            }
        }
    }

    pub(crate) fn override_service(&self) -> Option<Service> {
        match self {
            Self::Scheme(service) | Self::Form(service) | Self::NotPrivate(service) => *service,
            Self::CapabilitiesRequest { index_override, .. }
            | Self::CapabilitiesStatus { index_override, .. } => {
                index_override.then_some(Service::Index)
            }
            _ => None,
        }
    }
}

impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scheme(_) => f.write_str(Self::address_line(AddressError::Scheme)),
            Self::Form(_) => f.write_str(Self::address_line(AddressError::Form)),
            Self::NotPrivate(_) => f.write_str(Self::address_line(AddressError::NotPrivate)),
            Self::ListRequest { node, detail } => {
                write!(
                    f,
                    "HitIt could not read the service list of {node}: {detail}."
                )
            }
            Self::ListJson(node) => write!(f, "The service list of {node} is not valid JSON."),
            Self::ListVersion(node) => {
                write!(f, "The service list of {node} does not have version 1.")
            }
            Self::ListIndex(node) => write!(f, "The service list of {node} has no index address."),
            Self::ListBase { node, service } => {
                let service = match service {
                    Service::Index => "an index",
                    Service::ImageCache => "an image cache",
                    Service::Lyrics => "a lyrics",
                    Service::Relay => "a relay",
                };
                write!(
                    f,
                    "The service list of {node} has {service} address that is not valid."
                )
            }
            Self::CapabilitiesRequest { index, detail, .. } => {
                write!(f, "HitIt could not reach the index at {index}: {detail}.")
            }
            Self::CapabilitiesStatus { index, status, .. } => {
                write!(f, "The index at {index} gave HTTP {status}.")
            }
        }
    }
}

impl std::error::Error for NodeError {}

pub(crate) trait NodeNetwork {
    fn service_list(&self, url: &str) -> (ListResponse, String);
    fn capabilities_status(&self, index: &str) -> Result<u16, String>;
}

pub(crate) struct HttpNodeNetwork;

impl NodeNetwork for HttpNodeNetwork {
    fn service_list(&self, url: &str) -> (ListResponse, String) {
        let result = crate::http_client::document()
            .get(url)
            .send()
            .and_then(|response| match response.status().as_u16() {
                200 => response
                    .bytes()
                    .map(|bytes| (ListResponse::Body(bytes.to_vec()), String::new())),
                404 => Ok((ListResponse::NotFound, String::new())),
                status => Ok((ListResponse::Failed, format!("HTTP {status}"))),
            });
        result.unwrap_or_else(|error| (ListResponse::Failed, error.without_url().to_string()))
    }

    fn capabilities_status(&self, index: &str) -> Result<u16, String> {
        crate::api::Client::node_check_status(index)
            .map_err(|error| crate::diagnostics::redact_endpoint_details(&format!("{error:#}")))
    }
}

pub(crate) fn optional_override(text: &str) -> Option<&str> {
    (!text.bytes().all(|byte| byte == b' ')).then_some(text)
}

pub(crate) fn check_settings(node: &str, overrides: &Overrides) -> Result<NodeSettings, NodeError> {
    let check_override = |base: Option<&str>, service| {
        base.and_then(optional_override)
            .map(check_base)
            .transpose()
            .map_err(|error| NodeError::address(error, Some(service)))
    };
    Ok(NodeSettings {
        node: check_base(node).map_err(|error| NodeError::address(error, None))?,
        overrides: Overrides {
            index: check_override(overrides.index.as_deref(), Service::Index)?,
            image_cache: check_override(overrides.image_cache.as_deref(), Service::ImageCache)?,
            lyrics: None,
            relay: check_override(overrides.relay.as_deref(), Service::Relay)?,
        },
    })
}

fn read_services(
    network: &impl NodeNetwork,
    node: &str,
    overrides: &Overrides,
) -> Result<Services, NodeError> {
    let url = service_list_url(node).map_err(|error| NodeError::address(error, None))?;
    let (response, detail) = network.service_list(&url);
    node_services(node, &response, overrides).map_err(|error| match error {
        ServicesError::Node(error) => NodeError::address(error, None),
        ServicesError::Override { service, error } => NodeError::address(error, Some(service)),
        ServicesError::List(ServiceListError::Json) => NodeError::ListJson(node.to_owned()),
        ServicesError::List(ServiceListError::Version) => NodeError::ListVersion(node.to_owned()),
        ServicesError::List(ServiceListError::MissingIndex) => {
            NodeError::ListIndex(node.to_owned())
        }
        ServicesError::List(ServiceListError::Base { service, .. }) => NodeError::ListBase {
            node: node.to_owned(),
            service,
        },
        ServicesError::Request => NodeError::ListRequest {
            node: node.to_owned(),
            detail,
        },
    })
}

pub(crate) fn check_change(
    network: &impl NodeNetwork,
    node: &str,
    overrides: &Overrides,
) -> Result<StoredBases, NodeError> {
    let settings = check_settings(node, overrides)?;
    let services = read_services(network, node, overrides)?;
    let index_override = settings.overrides.index.is_some();
    let status = network
        .capabilities_status(&services.index)
        .map_err(|detail| NodeError::CapabilitiesRequest {
            index: services.index.clone(),
            detail,
            index_override,
        })?;
    if status != 200 {
        return Err(NodeError::CapabilitiesStatus {
            index: services.index,
            status,
            index_override,
        });
    }
    Ok(StoredBases {
        settings,
        services,
        read_at: Utc::now(),
    })
}

#[derive(Debug)]
pub(crate) enum Resolution {
    Cached(StoredBases),
    Updated(StoredBases),
    Failed {
        retained: Option<StoredBases>,
        error: NodeError,
    },
}

pub(crate) fn resolve(
    network: &impl NodeNetwork,
    node: &str,
    overrides: &Overrides,
    stored: Option<StoredBases>,
    now: DateTime<Utc>,
) -> Resolution {
    let settings = NodeSettings {
        node: node.to_owned(),
        overrides: overrides.clone(),
    };
    let matching = stored.filter(|bases| bases.matches(&settings));
    if let Some(bases) = matching.as_ref().filter(|bases| !bases.is_due(now)) {
        return Resolution::Cached(bases.clone());
    }
    match read_services(network, node, overrides) {
        Ok(services) => Resolution::Updated(StoredBases {
            settings,
            services,
            read_at: now,
        }),
        Err(error) => Resolution::Failed {
            retained: matching,
            error,
        },
    }
}

pub(crate) fn stored_path() -> Result<PathBuf> {
    Ok(crate::config::app_data_dir()?.join("node-services.json"))
}

pub(crate) fn read_stored(path: &Path) -> Option<StoredBases> {
    let bases: StoredBases = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    check_base(&bases.services.index).ok()?;
    check_base(&bases.services.relay).ok()?;
    for base in [&bases.services.image_cache, &bases.services.lyrics]
        .into_iter()
        .flatten()
    {
        check_base(base).ok()?;
    }
    Some(bases)
}

fn with_store_lock<T>(path: &Path, update: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    let folder = path
        .parent()
        .context("The stored bases path has no parent folder.")?;
    fs::create_dir_all(folder)?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("lock"))?;
    lock.lock()?;
    update(folder)
}

fn persist_stored(path: &Path, folder: &Path, bases: &StoredBases) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    serde_json::to_writer(&mut file, bases)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

fn write_stored(path: &Path, bases: &StoredBases) -> Result<()> {
    with_store_lock(path, |folder| persist_stored(path, folder, bases))
}

fn write_stored_if_current(
    path: &Path,
    previous: Option<&StoredBases>,
    bases: &StoredBases,
) -> Result<()> {
    with_store_lock(path, |folder| {
        if read_stored(path).as_ref() == previous {
            persist_stored(path, folder, bases)?;
        }
        Ok(())
    })
}

pub(crate) fn invalidate_matching_store(path: &Path, settings: &NodeSettings) -> Result<()> {
    with_store_lock(path, |_| {
        if read_stored(path).is_some_and(|bases| bases.matches(settings)) {
            fs::remove_file(path)?;
        }
        Ok(())
    })
}

pub(crate) fn write_default_store(bases: &StoredBases) -> Result<()> {
    write_stored(&stored_path()?, bases)
}

/// A node problem that goes to the Inbox.
pub(crate) enum NodeNotice {
    /// The app could not read the service list.
    Read(NodeError),
    /// The app could not save the service bases. The error is the cause.
    Store(anyhow::Error),
}

/// The English text for the command line. The app uses `node_notice_message`.
impl fmt::Display for NodeNotice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => fmt::Display::fmt(error, f),
            Self::Store(error) => {
                write!(f, "HitIt could not save the service bases: {error:#}")
            }
        }
    }
}

pub(crate) struct NodeStartup {
    pub(crate) endpoint: MusicIndexEndpoint,
    pub(crate) relay_base: ConfigField<String>,
    pub(crate) stored: Option<StoredBases>,
    pub(crate) notice: Option<NodeNotice>,
}

impl NodeStartup {
    pub(crate) fn for_app(settings: ConfigField<NodeSettings>) -> Self {
        #[cfg(not(test))]
        {
            Self::prepare(settings, true)
        }
        #[cfg(test)]
        {
            tests::prepare_offline(settings)
        }
    }

    pub(crate) fn prepare(settings: ConfigField<NodeSettings>, defer_refresh: bool) -> Self {
        let settings = match settings {
            Ok(settings) => settings,
            Err(issue) => {
                return Self {
                    endpoint: MusicIndexEndpoint::from_field(Err(issue)),
                    relay_base: Err(issue),
                    stored: None,
                    notice: None,
                }
            }
        };
        let path = stored_path();
        let stored = path.as_ref().ok().and_then(|path| read_stored(path));
        Self::load(
            &HttpNodeNetwork,
            &settings,
            stored.clone(),
            defer_refresh,
            |bases| {
                let path = path?;
                if defer_refresh {
                    write_stored(&path, bases)
                } else {
                    write_stored_if_current(&path, stored.as_ref(), bases)
                }
            },
        )
    }

    fn load(
        network: &impl NodeNetwork,
        settings: &NodeSettings,
        stored: Option<StoredBases>,
        defer_refresh: bool,
        write: impl FnOnce(&StoredBases) -> Result<()>,
    ) -> Self {
        if defer_refresh && stored.as_ref().is_some_and(|bases| bases.matches(settings)) {
            return Self::from_stored(stored, settings, None);
        }
        match resolve(
            network,
            &settings.node,
            &settings.overrides,
            stored,
            Utc::now(),
        ) {
            Resolution::Updated(mut bases) => {
                bases.read_at = Utc::now();
                let notice = write(&bases).err().map(NodeNotice::Store);
                Self::from_stored(Some(bases), settings, notice)
            }
            Resolution::Cached(bases) => Self::from_stored(Some(bases), settings, None),
            Resolution::Failed { retained, error } => {
                let notice = retained.is_none().then_some(NodeNotice::Read(error));
                Self::from_stored(retained, settings, notice)
            }
        }
    }

    fn from_stored(
        stored: Option<StoredBases>,
        settings: &NodeSettings,
        notice: Option<NodeNotice>,
    ) -> Self {
        let (endpoint, relay_base) = stored.as_ref().map_or_else(
            || {
                let overrides = Overrides {
                    relay: settings.overrides.relay.clone(),
                    ..Overrides::default()
                };
                let relay = node_services(&settings.node, &ListResponse::NotFound, &overrides)
                    .map_or_else(|_| settings.node.clone(), |services| services.relay);
                (
                    MusicIndexEndpoint::from_field(Ok(settings.node.clone())),
                    relay,
                )
            },
            |bases| (bases.endpoint(), bases.services.relay.clone()),
        );
        Self {
            endpoint,
            relay_base: Ok(relay_base),
            stored,
            notice,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;

    use super::*;

    pub(crate) const INDEX: &str = "https://index.example";
    const GOOD: &[u8] = br#"{"version":1,"index":"https://index.example","image_cache":"https://art.example","lyrics":"https://lyrics.example"}"#;

    pub(crate) struct FakeNetwork {
        pub(crate) list: ListResponse,
        pub(crate) status: Result<u16, String>,
        pub(crate) lists: Cell<usize>,
        pub(crate) capabilities: Cell<usize>,
    }

    impl FakeNetwork {
        pub(crate) fn new(list: ListResponse, status: u16) -> Self {
            Self {
                list,
                status: Ok(status),
                lists: Cell::new(0),
                capabilities: Cell::new(0),
            }
        }

        pub(crate) fn good(status: u16) -> Self {
            Self::new(ListResponse::Body(GOOD.to_vec()), status)
        }
    }

    impl NodeNetwork for FakeNetwork {
        fn service_list(&self, _: &str) -> (ListResponse, String) {
            self.lists.set(self.lists.get() + 1);
            (self.list.clone(), "HTTP 503".into())
        }

        fn capabilities_status(&self, _: &str) -> Result<u16, String> {
            self.capabilities.set(self.capabilities.get() + 1);
            self.status.clone()
        }
    }

    #[test]
    fn adr_0130_relay_uses_the_list_then_index_and_accepts_an_override() {
        let node = "https://node.example";
        let list = br#"{"version":1,"index":"https://index.example","image_cache":"https://art.example","lyrics":"https://lyrics.example","relay":"https://relay.example"}"#;
        let network = FakeNetwork::new(ListResponse::Body(list.to_vec()), 200);
        let overrides = Overrides::default();
        let listed = read_services(&network, node, &overrides).unwrap();
        assert_eq!(listed.relay, "https://relay.example");

        let fallback = read_services(&FakeNetwork::good(200), node, &overrides).unwrap();
        assert_eq!(fallback.relay, fallback.index);

        let overrides = Overrides {
            relay: Some("https://override.example".into()),
            ..overrides
        };
        let overridden = read_services(&network, node, &overrides).unwrap();
        assert_eq!(
            overridden,
            Services {
                relay: "https://override.example".into(),
                ..listed
            }
        );
    }

    #[test]
    fn adr_0130_cached_services_without_a_relay_use_the_index_base() {
        let settings = NodeSettings::default();
        let now = Utc::now();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("node-services.json");
        let legacy = serde_json::json!({
            "settings": {
                "node": settings.node,
                "overrides": {"index": null, "image_cache": null, "lyrics": "https://old.example"}
            },
            "services": {"index": INDEX, "image_cache": null, "lyrics": null},
            "read_at": now
        });
        fs::write(&path, legacy.to_string()).unwrap();
        let stored = read_stored(&path).unwrap();
        assert_eq!(stored.settings, settings);
        assert_eq!(stored.services.relay, INDEX);

        let network = FakeNetwork::good(200);
        assert!(matches!(
            resolve(
                &network,
                &settings.node,
                &settings.overrides,
                Some(stored),
                now
            ),
            Resolution::Cached(_)
        ));
        assert_eq!(network.lists.get(), 0);
    }

    #[test]
    fn adr_0130_capabilities_check_reports_the_redirect_status() {
        use std::io::{Read as _, Write as _};

        let listener = crate::test_ports::fresh_local_listener().unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            drop(listener);
            let mut request = [0; 4096];
            assert!(stream.read(&mut request).unwrap() > 0);
            write!(
                stream,
                "HTTP/1.1 302 Found\r\nLocation: http://{addr}/success\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
        });
        let index = format!("http://{addr}");
        let status = HttpNodeNetwork.capabilities_status(&index);
        server.join().unwrap();
        assert_eq!(status, Ok(302));
    }

    #[test]
    fn adr_0130_cli_keeps_a_store_written_after_its_first_read() {
        let settings = NodeSettings::default();
        let network = FakeNetwork::good(200);
        let mut previous = check_change(&network, &settings.node, &settings.overrides).unwrap();
        previous.read_at -= READ_INTERVAL;
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("node-services.json");
        write_stored(&path, &previous).unwrap();
        let observed = read_stored(&path).unwrap();
        let mut later = previous.clone();
        later.read_at += TimeDelta::hours(1);
        write_stored(&path, &later).unwrap();
        let update = check_change(&network, &settings.node, &settings.overrides).unwrap();
        write_stored_if_current(&path, Some(&observed), &update).unwrap();
        assert_eq!(read_stored(&path), Some(later.clone()));
        write_stored_if_current(&path, Some(&later), &update).unwrap();
        assert_eq!(read_stored(&path), Some(update));
    }

    #[test]
    fn adr_0130_node_addresses_with_end_slashes_use_the_stored_bases() {
        let network = FakeNetwork::good(200);
        let settings = NodeSettings {
            node: "https://node.example/path///".into(),
            ..NodeSettings::default()
        };
        let mut bases = check_change(&network, &settings.node, &settings.overrides).unwrap();
        bases.settings.node = "https://node.example/path/".into();
        let startup = NodeStartup::load(&network, &settings, Some(bases.clone()), true, |_| {
            panic!("Startup uses the stored bases.");
        });
        assert_eq!(startup.stored, Some(bases.clone()));
        assert!(matches!(
            resolve(
                &network,
                &settings.node,
                &settings.overrides,
                Some(bases),
                Utc::now()
            ),
            Resolution::Cached(_)
        ));
        assert_eq!(network.lists.get(), 1);
    }

    #[test]
    fn adr_0130_a_read_time_that_overflows_is_due_now() {
        let network = FakeNetwork::good(200);
        let settings = NodeSettings::default();
        let mut bases = check_change(&network, &settings.node, &settings.overrides).unwrap();
        bases.read_at = DateTime::<Utc>::MAX_UTC;
        assert!(bases.next_read().is_none());
        assert!(bases.is_due(Utc::now()));
    }

    #[test]
    fn adr_0130_resolves_cache_age_and_keeps_the_last_good_bases() {
        let node = "https://node.example";
        let overrides = Overrides::default();
        let now = Utc::now();
        let network = FakeNetwork::good(200);
        let Resolution::Updated(bases) = resolve(&network, node, &overrides, None, now) else {
            panic!("Expected the first service list.");
        };
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("node-services.json");
        write_stored(&path, &bases).unwrap();
        let stored = read_stored(&path);
        assert_eq!(stored.as_ref(), Some(&bases));
        assert_eq!(network.lists.get(), 1);
        assert!(matches!(
            resolve(&network, node, &overrides, stored.clone(), now),
            Resolution::Cached(_)
        ));
        assert_eq!(network.lists.get(), 1);
        let due = now + READ_INTERVAL;
        assert!(matches!(
            resolve(&network, node, &overrides, stored.clone(), due),
            Resolution::Updated(_)
        ));
        assert_eq!(network.lists.get(), 2);
        let failed = FakeNetwork::new(ListResponse::Failed, 200);
        let Resolution::Failed { retained, .. } =
            resolve(&failed, node, &overrides, stored.clone(), due)
        else {
            panic!("Expected a failed read.");
        };
        assert_eq!(retained, stored);
        assert_eq!(failed.lists.get(), 1);
        assert!(matches!(
            resolve(&failed, "https://other.example", &overrides, stored, due),
            Resolution::Failed { retained: None, .. }
        ));
    }

    #[test]
    fn adr_0130_uses_the_node_on_404_and_changes_only_the_overridden_service() {
        let node = "https://node.example";
        let missing = FakeNetwork::new(ListResponse::NotFound, 200);
        let Resolution::Updated(bases) =
            resolve(&missing, node, &Overrides::default(), None, Utc::now())
        else {
            panic!("Expected the legacy index base.");
        };
        assert_eq!(bases.services.index, node);
        let overrides = Overrides {
            image_cache: Some("https://override.example".into()),
            ..Overrides::default()
        };
        let network = FakeNetwork::good(200);
        let Resolution::Updated(bases) = resolve(&network, node, &overrides, None, Utc::now())
        else {
            panic!("Expected the service list.");
        };
        assert_eq!(bases.services.index, INDEX);
        assert_eq!(
            bases.services.image_cache.as_deref(),
            Some("https://override.example")
        );
        assert_eq!(
            bases.services.lyrics.as_deref(),
            Some("https://lyrics.example")
        );
    }

    #[test]
    fn adr_0130_app_defers_stale_refresh_and_reports_the_first_failed_read() {
        let settings = NodeSettings::default();
        let network = FakeNetwork::new(ListResponse::Failed, 200);
        let stale = StoredBases {
            settings: settings.clone(),
            services: Services {
                index: INDEX.into(),
                image_cache: None,
                lyrics: None,
                relay: INDEX.into(),
            },
            read_at: Utc::now() - READ_INTERVAL,
        };
        let startup = NodeStartup::load(&network, &settings, Some(stale), true, |_| {
            panic!("Startup uses the stored bases.");
        });
        assert_eq!(network.lists.get(), 0);
        assert_eq!(startup.endpoint.require().unwrap(), INDEX);
        assert!(startup.stored.is_some());
        assert!(startup.notice.is_none());

        let startup = NodeStartup::load(&network, &settings, None, true, |_| {
            panic!("A failed read cannot write stored bases.");
        });
        assert_eq!(network.lists.get(), 1);
        assert_eq!(startup.endpoint.require().unwrap(), settings.node);
        assert!(startup.stored.is_none());
        assert_eq!(
            startup.notice.unwrap().to_string(),
            format!(
                "HitIt could not read the service list of {}: HTTP 503.",
                settings.node
            )
        );
    }

    pub(crate) fn prepare_offline(
        settings: crate::config::ConfigField<NodeSettings>,
    ) -> NodeStartup {
        match settings {
            Ok(settings) => NodeStartup::load(
                &FakeNetwork::new(ListResponse::NotFound, 200),
                &settings,
                None,
                true,
                |_| Ok(()),
            ),
            Err(issue) => NodeStartup {
                endpoint: MusicIndexEndpoint::from_field(Err(issue)),
                relay_base: Err(issue),
                stored: None,
                notice: None,
            },
        }
    }
}
