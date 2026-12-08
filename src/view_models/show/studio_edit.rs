//! Live item form state and merge patches (ADR 0123 Decisions 5, 7 and 10).

#![warn(clippy::pedantic)]

use crate::api::PaymentRoute;
use crate::broadcast::studio::{
    FieldPatch, LiveContentLink, LiveEnclosure, LiveItem, LiveItemFields, LiveItemPatch,
    LiveItemValue, LiveRecipient, LiveValue, StudioCommand, StudioFailure,
};
use crate::view_models::form_field::{FormFieldLabel, FormSubmitState, RequiredFieldState};
use crate::view_models::startup::StartupAvailability;
use crate::view_models::value_routes::{view_for_routes, ValueRoutesView, PART_SEPARATOR};

use super::EventSelectionInput;

pub(crate) const FIELD_COUNT: usize = 9;
pub(crate) const ANNOUNCEMENT: &str = "Studio announces each change to podcast apps.";
pub(crate) const PAYMENTS: &str = "Payments";
pub(crate) const FEED_PAYMENTS: &str = "Feed payments";
pub(crate) const SHOW_PAYMENTS: &str = "Payments for this show";
pub(crate) const PAYMENT_EXPLANATION: &str =
    "Listeners pay these recipients while the show is live.";

pub(crate) const ADD_RECIPIENT: &str = "Add recipient";
pub(crate) const REMOVE_RECIPIENT: &str = "Remove recipient";
pub(crate) const SUBJECT_CHANGED: &str =
    "The event or show feed changed. Open the edit sheet again.";

pub(crate) fn labels() -> Vec<FormFieldLabel> {
    vec![
        FormFieldLabel::required("Title", "Add the title."),
        FormFieldLabel::optional("Description"),
        FormFieldLabel::optional("Image address"),
        FormFieldLabel::required("Start (RFC 3339, with time zone)", "Add the start time."),
        FormFieldLabel::optional("End (RFC 3339, with time zone)"),
        FormFieldLabel::required("Stream address", "Add the stream address."),
        FormFieldLabel::optional("Stream type"),
        FormFieldLabel::optional("Content link address"),
        FormFieldLabel::optional("Content link text"),
    ]
}

pub(crate) fn recipient_labels() -> Vec<FormFieldLabel> {
    vec![
        FormFieldLabel::optional("Name"),
        FormFieldLabel::required("Type (lnaddress or node)", "Add the recipient type."),
        FormFieldLabel::required("Address", "Add the recipient address."),
        FormFieldLabel::required("Split", "Add the recipient split."),
    ]
}

pub(crate) fn recipient_values(recipient: &LiveRecipient) -> Vec<String> {
    [
        &recipient.name,
        &recipient.recipient_type,
        &recipient.address,
        &recipient.split,
    ]
    .into_iter()
    .map(|value| value.clone().unwrap_or_default())
    .collect()
}

pub(crate) fn event_values(event: &EventSelectionInput) -> Result<Vec<LiveValue>, String> {
    use crate::broadcast::live_value::{live_item_uri, live_value_uri};
    Ok(vec![
        LiveValue {
            protocol: "socket.io".into(),
            uri: live_value_uri(&event.endpoint, &event.event_id).map_err(|e| e.to_string())?,
        },
        LiveValue {
            protocol: "musicindex".into(),
            uri: live_item_uri(&event.endpoint, &event.event_id).map_err(|e| e.to_string())?,
        },
    ])
}

#[derive(Clone, Debug)]
pub(crate) struct StudioEditVm {
    pub(crate) guid: Option<String>,
    pub(crate) values: Vec<String>,
    pub(crate) live_values: Vec<LiveValue>,
    pub(crate) feed_payments: bool,
    pub(crate) recipients: Vec<LiveRecipient>,
    pub(crate) recipient_required: Vec<[RequiredFieldState; 4]>,
    pub(crate) required: [RequiredFieldState; FIELD_COUNT],
    pub(crate) errors: Vec<Option<String>>,
    pub(crate) message: Option<String>,
    pub(crate) payment_error: Option<String>,
    pub(crate) running: bool,
    pub(crate) worker_busy: bool,
    pub(crate) created_guid: Option<String>,
    original: LiveItemFields,
    payment_block: LiveItemValue,
}

impl StudioEditVm {
    pub(crate) fn new(
        event: &EventSelectionInput,
        items: &[LiveItem],
        editing: Option<&LiveItem>,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Self, String> {
        let latest = items.iter().max_by_key(|item| {
            item.fields
                .start
                .as_deref()
                .and_then(|start| chrono::DateTime::parse_from_rfc3339(start).ok())
        });
        let mut fields = editing
            .or(latest)
            .map(|item| item.fields.clone())
            .unwrap_or_default();
        if editing.is_none() {
            fields.title.clone_from(&event.label);
            let next = (now.timestamp().div_euclid(900) + 1) * 900;
            fields.start = chrono::DateTime::from_timestamp(next, 0).map(|time| time.to_rfc3339());
        }
        let values = vec![
            fields.title.clone(),
            fields.description.clone(),
            fields.image.clone(),
            fields.start.clone(),
            fields.end.clone(),
            fields.enclosure.as_ref().and_then(|e| e.url.clone()),
            fields.enclosure.as_ref().and_then(|e| e.media_type.clone()),
            fields.content_link.as_ref().and_then(|l| l.url.clone()),
            fields.content_link.as_ref().and_then(|l| l.text.clone()),
        ]
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect();
        let payment_block = fields.value.clone().unwrap_or_else(|| LiveItemValue {
            value_type: Some("lightning".into()),
            method: Some("keysend".into()),
            ..Default::default()
        });
        Ok(Self {
            guid: editing.map(|item| item.guid.clone()),
            values,
            // Editing an unrelated item must keep its event addresses.
            live_values: editing
                .map_or_else(|| event_values(event), |item| Ok(item.live_values.clone()))?,
            feed_payments: fields.value.is_none(),
            recipients: payment_block.recipients.clone(),
            recipient_required: vec![
                [RequiredFieldState::default(); 4];
                payment_block.recipients.len()
            ],
            required: [RequiredFieldState::default(); FIELD_COUNT],
            errors: vec![None; FIELD_COUNT],
            message: None,
            payment_error: None,
            running: false,
            worker_busy: false,
            created_guid: None,
            original: editing.map(|item| item.fields.clone()).unwrap_or_default(),
            payment_block,
        })
    }

    pub(crate) fn title(&self) -> &'static str {
        if self.guid.is_some() {
            "Edit Live Item"
        } else {
            "Prepare Live Item"
        }
    }

    pub(crate) fn confirm_label(&self) -> &'static str {
        if self.running {
            "Saving…"
        } else if self.worker_busy {
            "Waiting for Studio…"
        } else {
            "Save"
        }
    }

    pub(crate) fn submit_state(&self) -> FormSubmitState {
        FormSubmitState::for_form(
            self.running || self.worker_busy,
            crate::view_models::form_field::form_can_submit(&labels(), &self.values)
                && (self.feed_payments
                    || !self.recipients.is_empty()
                        && self.recipients.iter().all(|recipient| {
                            crate::view_models::form_field::form_can_submit(
                                &recipient_labels(),
                                &recipient_values(recipient),
                            )
                        })),
        )
    }

    pub(crate) fn controls_available(&self) -> StartupAvailability {
        if self.running || self.worker_busy {
            StartupAvailability::Unavailable
        } else {
            StartupAvailability::Available
        }
    }

    pub(crate) fn add_recipient(&mut self) {
        if self.controls_available() != StartupAvailability::Available {
            return;
        }
        self.recipients.push(LiveRecipient {
            recipient_type: Some("lnaddress".into()),
            split: Some("1".into()),
            ..LiveRecipient::default()
        });
        self.recipient_required
            .push([RequiredFieldState::default(); 4]);
    }

    pub(crate) fn remove_recipient(&mut self, index: usize) {
        if self.controls_available() == StartupAvailability::Available
            && index < self.recipients.len()
        {
            self.recipients.remove(index);
            self.recipient_required.remove(index);
        }
    }

    pub(crate) fn live_value_lines(&self) -> Vec<String> {
        self.live_values
            .iter()
            .map(|value| format!("{}: {}", value.protocol, value.uri))
            .collect()
    }

    pub(crate) fn recipient_summaries(&self) -> Vec<String> {
        let routes = self.payment_routes();
        (0..self.recipients.len())
            .map(|index| {
                routes
                    .groups
                    .iter()
                    .flat_map(|group| &group.rows)
                    .find(|row| row.index == index)
                    .map_or_else(String::new, |row| {
                        format!(
                            "{}{PART_SEPARATOR}{}",
                            row.share_text,
                            row.short_address.as_deref().unwrap_or_default()
                        )
                    })
            })
            .collect()
    }

    pub(crate) fn first_missing_recipient(&self) -> Option<(usize, usize)> {
        if self.feed_payments {
            return None;
        }
        self.recipients
            .iter()
            .enumerate()
            .find_map(|(index, recipient)| {
                crate::view_models::form_field::first_missing(
                    &recipient_labels(),
                    &recipient_values(recipient),
                )
                .map(|field| (index, field))
            })
    }

    pub(crate) fn payment_routes(&self) -> ValueRoutesView {
        let routes: Vec<_> = self.recipients.iter().map(recipient_route).collect();
        view_for_routes(&routes)
    }

    pub(crate) fn field_missing(&self, index: usize) -> bool {
        labels()[index].required && self.required[index].is_missing(&self.values[index])
    }

    pub(crate) fn recipient_missing(&self, index: usize, field: usize) -> bool {
        recipient_labels()[field].required
            && self.recipient_required[index][field]
                .is_missing(&recipient_values(&self.recipients[index])[field])
    }

    pub(crate) fn field_error(&self, index: usize) -> Option<String> {
        self.errors[index].clone().or_else(|| {
            self.field_missing(index)
                .then(|| labels()[index].error_line.to_owned())
        })
    }

    pub(crate) fn apply_failure(&mut self, failure: &StudioFailure) {
        self.running = false;
        if let StudioFailure::Refused(refusal) = failure {
            if matches!(
                refusal.code.as_str(),
                "live_item_invalid" | "field_required"
            ) {
                let path = refusal.field.as_deref().unwrap_or_default();
                let field = path.split('.').next().unwrap_or_default();
                if field == "value" {
                    self.payment_error = Some(refusal.message.clone());
                    return;
                }
                let index = match field {
                    "title" => Some(0),
                    "description" => Some(1),
                    "image" => Some(2),
                    "start" => Some(3),
                    "end" => Some(4),
                    "enclosure" => Some(if path.rsplit('.').next() == Some("type") {
                        6
                    } else {
                        5
                    }),
                    "content_link" => Some(if path.rsplit('.').next() == Some("text") {
                        8
                    } else {
                        7
                    }),
                    _ => None,
                };
                if let Some(index) = index {
                    self.errors[index] = Some(refusal.message.clone());
                    return;
                }
            }
        }
        self.message = Some(super::studio::failure_words(failure, "", ""));
    }

    pub(crate) fn command(&mut self, grant_id: i64) -> Option<StudioCommand> {
        if self.running || self.worker_busy {
            return None;
        }
        self.message = None;
        for state in &mut self.required {
            state.touch();
        }
        if !self.feed_payments {
            for states in &mut self.recipient_required {
                for state in states {
                    state.touch();
                }
            }
            if self.recipients.is_empty() {
                self.payment_error = Some("Add a Lightning recipient.".into());
            }
        }
        if self.submit_state() != FormSubmitState::On {
            return None;
        }
        let fields = match self.fields() {
            Ok(fields) => fields,
            Err(message) => {
                self.message = Some(message);
                return None;
            }
        };
        self.running = true;
        Some(if let Some(guid) = &self.guid {
            StudioCommand::Change {
                grant_id,
                guid: guid.clone(),
                fields: Box::new({
                    let mut patch = patch(&self.original, fields);
                    if self.feed_payments {
                        patch.value = FieldPatch::Clear;
                    }
                    patch
                }),
            }
        } else {
            StudioCommand::Prepare {
                existing: self.created_guid.clone(),
                grant_id,
                fields: Box::new(fields),
                values: self.live_values.clone(),
            }
        })
    }

    fn fields(&self) -> Result<LiveItemFields, String> {
        let enclosure = LiveEnclosure {
            url: edited_text(
                self.original
                    .enclosure
                    .as_ref()
                    .and_then(|e| e.url.as_ref()),
                &self.values[5],
            ),
            media_type: edited_text(
                self.original
                    .enclosure
                    .as_ref()
                    .and_then(|e| e.media_type.as_ref()),
                &self.values[6],
            ),
            length: self
                .original
                .enclosure
                .as_ref()
                .and_then(|e| e.length.clone()),
        };
        let content_link = LiveContentLink {
            url: edited_text(
                self.original
                    .content_link
                    .as_ref()
                    .and_then(|link| link.url.as_ref()),
                &self.values[7],
            ),
            text: edited_text(
                self.original
                    .content_link
                    .as_ref()
                    .and_then(|link| link.text.as_ref()),
                &self.values[8],
            ),
        };
        let value = if self.feed_payments {
            None
        } else {
            if self.recipients.is_empty() {
                return Err("Add a Lightning recipient.".into());
            }
            for recipient in &self.recipients {
                let route = recipient_route(recipient);
                if !crate::rss::value_routes::is_lightning_route(&route)
                    || recipient
                        .address
                        .as_deref()
                        .is_none_or(|address| address.trim().is_empty())
                {
                    return Err("Use a Lightning lnaddress or node recipient.".into());
                }
                if route
                    .split
                    .is_none_or(|split| !split.is_finite() || split < 0.0)
                {
                    return Err("Add a valid split for each recipient.".into());
                }
            }
            let mut block = self.payment_block.clone();
            if !crate::rss::value_routes::is_lightning_block_type(block.value_type.as_deref()) {
                return Err("Use Lightning payments for this show.".into());
            }
            block.recipients.clone_from(&self.recipients);
            Some(block)
        };
        Ok(LiveItemFields {
            title: edited_text(self.original.title.as_ref(), &self.values[0]),
            description: edited_text(self.original.description.as_ref(), &self.values[1]),
            image: edited_text(self.original.image.as_ref(), &self.values[2]),
            start: edited_text(self.original.start.as_ref(), &self.values[3]),
            end: edited_text(self.original.end.as_ref(), &self.values[4]),
            enclosure: Some(enclosure),
            content_link: (content_link.url.is_some()
                || content_link.text.is_some()
                || self.original.content_link.as_ref() == Some(&content_link))
            .then_some(content_link),
            value,
        })
    }
}

fn edited_text(original: Option<&String>, text: &str) -> Option<String> {
    if original.is_some_and(|original| original == text) {
        original.cloned()
    } else {
        optional(text)
    }
}

fn optional(text: &str) -> Option<String> {
    (!text.trim().is_empty()).then(|| text.to_owned())
}

fn recipient_route(recipient: &LiveRecipient) -> PaymentRoute {
    PaymentRoute {
        recipient_name: recipient.name.clone(),
        route_type: recipient.recipient_type.clone(),
        address: recipient.address.clone(),
        split: recipient.split.as_deref().and_then(|s| s.parse().ok()),
        fee: recipient.fee.as_deref().map(|fee| fee == "true"),
        custom_key: recipient.custom_key.clone(),
        custom_value: recipient.custom_value.clone(),
    }
}

fn difference<T: PartialEq>(old: Option<&T>, new: Option<T>) -> FieldPatch<T> {
    if old == new.as_ref() {
        FieldPatch::Keep
    } else {
        new.map_or(FieldPatch::Clear, FieldPatch::Set)
    }
}

fn patch(old: &LiveItemFields, new: LiveItemFields) -> LiveItemPatch {
    LiveItemPatch {
        title: difference(old.title.as_ref(), new.title),
        description: difference(old.description.as_ref(), new.description),
        image: difference(old.image.as_ref(), new.image),
        start: difference(old.start.as_ref(), new.start),
        end: difference(old.end.as_ref(), new.end),
        enclosure: difference(old.enclosure.as_ref(), new.enclosure),
        content_link: difference(old.content_link.as_ref(), new.content_link),
        value: difference(old.value.as_ref(), new.value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::broadcast::studio::StudioRefusal;
    use crate::view_models::show::{EventKind, EventState};

    fn event() -> EventSelectionInput {
        EventSelectionInput {
            show_feed_guid: Some("feed".into()),
            created_at: 0,
            last_checked_at: None,
            label: Some("My show".into()),
            event_id: "event".into(),
            endpoint: "https://relay.example".into(),
            token_path: String::new(),
            state: EventState::Live,
            token_file_missing: false,
            kind: EventKind::Created,
        }
    }

    fn now() -> chrono::DateTime<chrono::Utc> {
        "2026-12-08T12:07:00Z".parse().unwrap()
    }

    fn item(start: &str) -> LiveItem {
        LiveItem {
            guid: start.into(),
            status: "pending".into(),
            fields: LiveItemFields {
                title: Some("Earlier title".into()),
                start: Some(start.into()),
                description: Some("Description".into()),
                image: Some("https://example.org/image.png".into()),
                end: Some("2026-12-08T13:00:00Z".into()),
                enclosure: Some(LiveEnclosure {
                    url: Some("https://example.org/stream".into()),
                    media_type: Some("audio/mpeg".into()),
                    length: None,
                }),
                content_link: Some(LiveContentLink {
                    url: Some("https://example.org/show".into()),
                    text: Some("Show page".into()),
                }),
                ..Default::default()
            },
            live_values: event_values(&event()).unwrap(),
        }
    }

    #[test]
    fn adr_0123_prepare_defaults_use_latest_start_and_first_feed_payments() {
        let first = StudioEditVm::new(&event(), &[], None, now()).unwrap();
        assert_eq!(first.values[0], "My show");
        assert_eq!(first.values[3], "2026-12-08T12:15:00+00:00");
        assert!(first.feed_payments);
        assert!(first.recipients.is_empty());
        assert_eq!(first.live_values, event_values(&event()).unwrap());
        let mut latest = item("2026-12-08T12:00:00Z");
        latest.fields.value = Some(LiveItemValue {
            value_type: Some("lightning".into()),
            method: Some("lnaddress".into()),
            recipients: vec![LiveRecipient {
                name: Some("Node".into()),
                recipient_type: Some("node".into()),
                address: Some("a".repeat(66)),
                split: Some("1".into()),
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut old = item("2026-12-07T12:00:00Z");
        old.fields.description = Some("Old".into());
        let items = [latest.clone(), old];
        let vm = StudioEditVm::new(&event(), &items, None, now()).unwrap();
        assert_eq!(vm.values[1], "Description");
        assert_eq!(vm.values[2], latest.fields.image.clone().unwrap());
        assert_eq!(vm.values[4], latest.fields.end.clone().unwrap());
        assert_eq!(vm.values[5], "https://example.org/stream");
        assert_eq!(vm.values[6], "audio/mpeg");
        assert_eq!(vm.values[7], "https://example.org/show");
        assert_eq!(vm.values[8], "Show page");
        assert!(!vm.feed_payments);
        assert_eq!(vm.recipients, latest.fields.value.unwrap().recipients);
        let exact = StudioEditVm::new(&event(), &[], None, "2026-12-08T12:15:00Z".parse().unwrap())
            .unwrap();
        assert_eq!(exact.values[3], "2026-12-08T12:30:00+00:00");
        let mut unnamed = event();
        unnamed.label = None;
        assert!(StudioEditVm::new(&unnamed, &items, None, now())
            .unwrap()
            .values[0]
            .is_empty());
    }

    #[test]
    fn adr_0123_edit_sends_keep_clear_and_set_and_preserves_event_values() {
        let item = item("2026-12-08T12:00:00Z");
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now()).unwrap();
        assert_eq!(vm.live_values, item.live_values);
        vm.values[0] = "New title".into();
        vm.values[1].clear();
        vm.values[4].clear();
        vm.values[7].clear();
        vm.values[8].clear();
        let StudioCommand::Change { fields, .. } = vm.command(7).unwrap() else {
            panic!("edit command")
        };
        assert_eq!(fields.title, FieldPatch::Set("New title".into()));
        assert_eq!(fields.description, FieldPatch::Clear);
        assert_eq!(fields.end, FieldPatch::Clear);
        assert_eq!(fields.content_link, FieldPatch::Clear);
        assert_eq!(fields.image, FieldPatch::Keep);
        assert_eq!(fields.start, FieldPatch::Keep);
        assert_eq!(fields.enclosure, FieldPatch::Keep);
        assert_eq!(fields.value, FieldPatch::Clear);
    }

    #[test]
    fn adr_0123_recipient_type_is_independent_of_block_method() {
        let mut item = item("2026-12-08T12:00:00Z");
        item.fields.value = Some(LiveItemValue {
            value_type: Some("lightning".into()),
            method: Some("lnaddress".into()),
            recipients: vec![LiveRecipient {
                recipient_type: Some("node".into()),
                address: Some("a".repeat(66)),
                split: Some("1".into()),
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now()).unwrap();
        let routes = vm.payment_routes();
        assert_eq!(routes.groups[0].rows[0].share_text, "100.0\u{a0}%");
        assert_eq!(
            routes.groups[0].rows[0].short_address,
            Some(musicindex_value::short_address(&"a".repeat(66)))
        );
        assert!(vm.command(7).is_some());
        vm.running = false;
        vm.recipients[0].recipient_type = Some("usdc".into());
        assert!(vm.command(7).is_none());
        assert_eq!(
            vm.message.as_deref(),
            Some("Use a Lightning lnaddress or node recipient.")
        );
        vm.recipients[0].recipient_type = Some("node".into());
        vm.recipients[0].address = Some("bad".into());
        assert!(vm.command(7).is_none());
    }

    #[test]
    fn adr_0123_required_fields_and_studio_refusals_have_field_error_lines() {
        let mut vm = StudioEditVm::new(&event(), &[], None, now()).unwrap();
        vm.values[0].clear();
        vm.values[3].clear();
        assert_eq!(vm.submit_state(), FormSubmitState::LooksOff);
        assert!(vm.command(7).is_none());
        for index in [0, 3, 5] {
            assert!(vm.field_error(index).is_some());
        }
        for index in [1, 2, 4, 6, 7, 8] {
            assert!(!vm.field_missing(index));
            assert!(vm.field_error(index).is_none());
        }

        for code in ["live_item_invalid", "field_required"] {
            for (field, index) in [("title", 0), ("start", 3), ("enclosure", 5)] {
                vm.apply_failure(&StudioFailure::Refused(StudioRefusal {
                    code: code.into(),
                    message: "Studio field error".into(),
                    field: Some(field.into()),
                }));
                assert_eq!(vm.field_error(index).as_deref(), Some("Studio field error"));
            }
        }
    }
    #[test]
    fn adr_0123_unchanged_empty_optional_fields_send_keep() {
        let mut item = item("2026-12-08T12:00:00Z");
        item.fields.description = Some(String::new());
        item.fields.image = Some(" ".into());
        item.fields.content_link = Some(LiveContentLink::default());
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now()).unwrap();
        let StudioCommand::Change { fields, .. } = vm.command(7).unwrap() else {
            panic!("edit command")
        };
        assert_eq!(fields.description, FieldPatch::Keep);
        assert_eq!(fields.image, FieldPatch::Keep);
        assert_eq!(fields.content_link, FieldPatch::Keep);
    }
    #[test]
    fn adr_0123_show_payment_fields_get_required_feedback_before_a_request() {
        let mut item = item("2026-12-08T12:00:00Z");
        item.fields.value = Some(LiveItemValue {
            recipients: vec![LiveRecipient::default()],
            ..LiveItemValue::default()
        });
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now()).unwrap();
        assert_eq!(vm.submit_state(), FormSubmitState::LooksOff);
        assert!(vm.command(7).is_none());
        assert_eq!(vm.first_missing_recipient(), Some((0, 1)));
        assert!(!vm.recipient_missing(0, 0));
        for field in 1..4 {
            assert!(vm.recipient_required[0][field].is_missing(""));
        }
    }
    #[test]
    fn adr_0123_recipient_edits_keep_required_state_and_worker_availability_together() {
        let mut vm = StudioEditVm::new(&event(), &[], None, now()).unwrap();
        vm.add_recipient();
        assert_eq!(vm.recipients.len(), 1);
        assert_eq!(vm.recipient_required.len(), 1);
        assert_eq!(
            vm.recipients[0].recipient_type.as_deref(),
            Some("lnaddress")
        );
        assert_eq!(vm.recipients[0].split.as_deref(), Some("1"));
        vm.feed_payments = false;
        assert_eq!(vm.first_missing_recipient(), Some((0, 2)));
        vm.worker_busy = true;
        assert_eq!(vm.controls_available(), StartupAvailability::Unavailable);
        vm.add_recipient();
        vm.remove_recipient(0);
        assert_eq!(vm.recipients.len(), 1);
        vm.worker_busy = false;
        vm.remove_recipient(0);
        assert!(vm.recipients.is_empty());
        assert!(vm.recipient_required.is_empty());
    }
}
