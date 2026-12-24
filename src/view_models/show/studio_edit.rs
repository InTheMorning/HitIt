//! Live item form state and merge patches (ADR 0123 Decisions 5, 7 and 10).

#![warn(clippy::pedantic)]

use chrono::{TimeZone, Timelike};

use crate::api::PaymentRoute;
use crate::broadcast::studio::{
    FieldPatch, LiveContentLink, LiveEnclosure, LiveItem, LiveItemFields, LiveItemPatch,
    LiveItemValue, LiveRecipient, LiveValue, StudioCommand, StudioFailure,
};
use crate::localization::{label, message};
use crate::view_models::form_field::{FormFieldLabel, FormSubmitState, RequiredFieldState};
use crate::view_models::format::{
    fmt_date, fmt_time_hm, local_offset_secs, parse_date, parse_time_hm,
};
use crate::view_models::startup::StartupAvailability;
use crate::view_models::value_routes::{view_for_routes, ValueRoutesView};

use super::EventSelectionInput;

pub(crate) const FIELD_COUNT: usize = 9;
pub(crate) fn announcement() -> &'static str {
    label("studio-edit-announcement")
}
pub(crate) fn payments() -> &'static str {
    label("studio-edit-payments")
}
pub(crate) fn feed_payments() -> &'static str {
    label("studio-edit-feed-payments")
}
pub(crate) fn show_payments() -> &'static str {
    label("studio-edit-show-payments")
}
pub(crate) fn payment_explanation() -> &'static str {
    label("studio-edit-payment-explanation")
}

pub(crate) fn song_part() -> &'static str {
    label("studio-song-part")
}
pub(crate) fn song_part_unit() -> &'static str {
    label("studio-song-part-unit")
}
pub(crate) fn song_part_explanation() -> &'static str {
    label("studio-song-part-explanation")
}
fn song_part_error() -> &'static str {
    label("studio-song-part-error")
}

pub(crate) fn add_recipient() -> &'static str {
    label("studio-edit-add-recipient")
}
pub(crate) fn remove_recipient() -> &'static str {
    label("studio-edit-remove-recipient")
}
pub(crate) fn subject_changed() -> &'static str {
    label("studio-edit-subject-changed")
}

fn no_end_time() -> &'static str {
    label("studio-form-end-none")
}

pub(crate) fn labels() -> Vec<FormFieldLabel> {
    vec![
        FormFieldLabel::required(
            label("studio-form-title"),
            label("studio-form-title-required"),
        ),
        FormFieldLabel::optional(label("studio-form-description")),
        FormFieldLabel::optional(label("studio-form-image")),
        FormFieldLabel::required(
            label("studio-form-start"),
            label("studio-form-start-time-required"),
        ),
        FormFieldLabel::optional(label("studio-form-end")),
        FormFieldLabel::required(
            label("studio-form-stream-address"),
            label("studio-form-stream-address-required"),
        ),
        FormFieldLabel::optional(label("studio-form-stream-type")),
        FormFieldLabel::optional(label("studio-form-content-link-address")),
        FormFieldLabel::optional(label("studio-form-content-link-text")),
    ]
}

pub(crate) fn recipient_labels() -> Vec<FormFieldLabel> {
    vec![
        FormFieldLabel::optional(label("studio-form-recipient-name")),
        FormFieldLabel::required(
            label("studio-form-recipient-address"),
            label("studio-form-recipient-address-required"),
        ),
        FormFieldLabel::required(
            label("studio-form-recipient-split"),
            label("studio-form-recipient-split-required"),
        ),
    ]
}

pub(crate) fn recipient_values(recipient: &LiveRecipient) -> Vec<String> {
    [&recipient.name, &recipient.address, &recipient.split]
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
    pub(crate) start: chrono::DateTime<chrono::Utc>,
    pub(crate) end: Option<chrono::DateTime<chrono::Utc>>,
    pub(crate) time_fields: [String; 4],
    pub(crate) time_errors: [Option<String>; 4],
    pub(crate) live_values: Vec<LiveValue>,
    pub(crate) feed_payments: bool,
    pub(crate) recipients: Vec<LiveRecipient>,
    pub(crate) song_part: String,
    pub(crate) recipient_required: Vec<[RequiredFieldState; 3]>,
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

#[derive(Clone, Copy)]
pub(crate) struct StudioEditDefaults {
    pub(crate) now: chrono::DateTime<chrono::Utc>,
    pub(crate) song_part: Option<u32>,
}

impl From<chrono::DateTime<chrono::Utc>> for StudioEditDefaults {
    fn from(now: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            now,
            song_part: None,
        }
    }
}

impl StudioEditVm {
    pub(crate) fn new(
        event: &EventSelectionInput,
        items: &[LiveItem],
        editing: Option<&LiveItem>,
        defaults: StudioEditDefaults,
    ) -> Result<Self, String> {
        let now = defaults.now;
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
        let next = (now.timestamp().div_euclid(900) + 1) * 900;
        let next = chrono::DateTime::from_timestamp(next, 0).unwrap_or(now);
        let start = if editing.is_some() {
            parse_time(fields.start.as_deref()).unwrap_or(next)
        } else {
            next
        };
        let end = if editing.is_some() {
            parse_time(fields.end.as_deref())
        } else {
            parse_time(fields.start.as_deref())
                .zip(parse_time(fields.end.as_deref()))
                .map(|(start, end)| end - start)
                .filter(|length| *length > chrono::Duration::zero())
                .and_then(|length| start.checked_add_signed(length))
        };
        if editing.is_none() {
            fields.title.clone_from(&event.label);
        }
        fields.start = time_text(fields.start.as_ref(), start);
        fields.end = end.and_then(|end| time_text(fields.end.as_ref(), end));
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
            ..Default::default()
        });
        Ok(Self {
            guid: editing.map(|item| item.guid.clone()),
            values,
            start,
            end,
            time_fields: formatted_time_fields(start, end),
            time_errors: std::array::from_fn(|_| None),
            // Editing an unrelated item must keep its event addresses.
            live_values: editing
                .map_or_else(|| event_values(event), |item| Ok(item.live_values.clone()))?,
            feed_payments: fields.value.is_none(),
            song_part: defaults.song_part.unwrap_or(90).to_string(),
            recipients: payment_block
                .recipients
                .iter()
                .cloned()
                .map(|mut recipient| {
                    recipient.recipient_type = recipient
                        .address
                        .as_deref()
                        .and_then(recipient_type)
                        .map(str::to_owned);
                    recipient
                })
                .collect(),
            recipient_required: vec![
                [RequiredFieldState::default(); 3];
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

    pub(crate) fn song_part_value(
        &self,
    ) -> Option<crate::broadcast::publisher_show_value::RemotePercentage> {
        let text = self.song_part.trim();
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        crate::broadcast::publisher_show_value::RemotePercentage::new(text.parse().ok()?).ok()
    }

    pub(crate) fn song_part_error(&self) -> Option<String> {
        (!self.feed_payments && self.song_part_value().is_none()).then(|| song_part_error().into())
    }

    pub(crate) fn song_part_result(&self) -> Option<String> {
        if self.feed_payments {
            return None;
        }
        self.song_part_value().map(|value| {
            message(
                "studio-song-part-remainder",
                &[("percent", ((100 - value.value()) as usize).into())],
            )
        })
    }

    pub(crate) fn show_value_routes(
        &self,
    ) -> Vec<crate::broadcast::publisher_show_value::ShowValueRoute> {
        self.recipients
            .iter()
            .map(|recipient| (&recipient_route(recipient)).into())
            .collect()
    }

    pub(crate) fn time_labels() -> [FormFieldLabel; 4] {
        [
            FormFieldLabel::required(
                label("studio-form-start-date"),
                label("studio-form-start-date-required"),
            ),
            FormFieldLabel::required(
                label("studio-form-start-time"),
                label("studio-form-start-time-required"),
            ),
            FormFieldLabel::optional(label("studio-form-end-date")),
            FormFieldLabel::optional(label("studio-form-end-time")),
        ]
    }

    pub(crate) fn time_field_error(&self, index: usize) -> Option<String> {
        self.time_errors[index].clone().or_else(|| {
            if index == 3 && self.end.is_some_and(|end| end <= self.start) {
                Some(label("studio-form-end-after-start").into())
            } else if index % 2 == 1 {
                self.errors[if index == 1 { 3 } else { 4 }].clone()
            } else {
                None
            }
        })
    }

    pub(crate) fn edit_time_field(&mut self, index: usize, text: String) {
        if self.controls_available() != StartupAvailability::Available {
            return;
        }
        self.time_fields[index] = text;
        self.errors[if index < 2 { 3 } else { 4 }] = None;
        self.time_errors[index] = None;
        if index >= 2
            && self.time_fields[2..]
                .iter()
                .all(|text| text.trim().is_empty())
        {
            self.end = None;
            self.time_errors[2..].fill(None);
            self.sync_time_values();
            return;
        }
        if index >= 2 && self.time_fields[index].trim().is_empty() {
            return;
        }
        let base = if index < 2 {
            self.start
        } else {
            self.end.unwrap_or(self.start + chrono::Duration::hours(1))
        };
        let offset = chrono::FixedOffset::east_opt(local_offset_secs(base.timestamp()));
        let Some(offset) = offset else {
            return;
        };
        let local = base.with_timezone(&offset).naive_local();
        let text = &self.time_fields[index];
        let date_time = if index.is_multiple_of(2) {
            parse_date(text).map(|date| date.and_time(local.time()))
        } else {
            parse_time_hm(text).map(|time| {
                let time = if time.hour() == local.hour() && time.minute() == local.minute() {
                    local.time()
                } else {
                    time
                };
                local.date().and_time(time)
            })
        };
        let changed = date_time.and_then(|date_time| {
            if date_time == local {
                Some(base)
            } else if cfg!(test) {
                Some(date_time.and_utc())
            } else {
                chrono::Local
                    .from_local_datetime(&date_time)
                    .single()
                    .map(|time| time.to_utc())
            }
        });
        let Some(changed) = changed else {
            self.time_errors[index] = Some(time_field_example(index, base.timestamp()));
            return;
        };
        if index < 2 {
            let delta = changed - self.start;
            let end = match self.end {
                Some(end) => {
                    let Some(end) = end.checked_add_signed(delta) else {
                        return;
                    };
                    Some(end)
                }
                None => None,
            };
            self.start = changed;
            self.end = end;
            if self.time_errors[2..].iter().all(Option::is_none) {
                let formatted = formatted_time_fields(self.start, self.end);
                self.time_fields[2..].clone_from_slice(&formatted[2..]);
            }
        } else {
            let new_end = self.end.is_none();
            self.end = Some(changed);
            let other = 5 - index;
            if new_end && self.time_fields[other].trim().is_empty() {
                self.time_fields[other]
                    .clone_from(&formatted_time_fields(self.start, self.end)[other]);
            }
        }
        self.sync_time_values();
    }

    pub(crate) fn blur_time_field(&mut self, index: usize) {
        if self.time_field_error(index).is_none()
            && !(index >= 2 && self.time_fields[index].trim().is_empty())
        {
            self.time_fields[index].clone_from(&formatted_time_fields(self.start, self.end)[index]);
        }
    }

    fn sync_time_values(&mut self) {
        self.values[3] = time_text(self.original.start.as_ref(), self.start).unwrap_or_default();
        self.values[4] = self
            .end
            .and_then(|end| time_text(self.original.end.as_ref(), end))
            .unwrap_or_default();
    }

    pub(crate) fn time_text(&self, index: usize) -> String {
        let format = |time: chrono::DateTime<chrono::Utc>| {
            crate::view_models::format::fmt_date_time_zone(time.timestamp()).unwrap_or_default()
        };
        if index == 3 {
            format(self.start)
        } else {
            self.end.map_or_else(
                || no_end_time().into(),
                |end| {
                    let minutes = (end - self.start).num_minutes();
                    // The end time field shows the error. Show no negative length.
                    let Ok(minutes) = usize::try_from(minutes) else {
                        return format(end);
                    };
                    if minutes == 0 {
                        return format(end);
                    }
                    message(
                        "studio-form-end-with-duration",
                        &[
                            ("end", format(end).into()),
                            ("hours", (minutes / 60).into()),
                            ("minutes", (minutes % 60).into()),
                        ],
                    )
                },
            )
        }
    }

    pub(crate) fn time_actions(&self, index: usize) -> Vec<(&'static str, &'static str, bool)> {
        let enabled = self.controls_available() == StartupAvailability::Available;
        if index == 3 {
            vec![
                (
                    "studio-start-day-before",
                    label("studio-form-start-day-before"),
                    enabled,
                ),
                (
                    "studio-start-earlier",
                    label("studio-form-start-earlier"),
                    enabled,
                ),
                (
                    "studio-start-later",
                    label("studio-form-start-later"),
                    enabled,
                ),
                (
                    "studio-start-next-day",
                    label("studio-form-start-next-day"),
                    enabled,
                ),
            ]
        } else if let Some(end) = self.end {
            vec![
                (
                    "studio-end-shorter",
                    label("studio-form-end-shorter"),
                    enabled && end - self.start > chrono::Duration::minutes(15),
                ),
                (
                    "studio-end-longer",
                    label("studio-form-end-longer"),
                    enabled,
                ),
                ("studio-end-none", no_end_time(), enabled),
            ]
        } else {
            vec![("studio-end-add", label("studio-form-end-add"), enabled)]
        }
    }

    pub(crate) fn step_time(&mut self, id: &str) -> bool {
        if ![3, 4]
            .into_iter()
            .flat_map(|index| self.time_actions(index))
            .any(|(action, _, enabled)| action == id && enabled)
        {
            return false;
        }
        let minutes = match id {
            "studio-start-day-before" => -1440,
            "studio-start-earlier" => -15,
            "studio-start-later" => 15,
            "studio-start-next-day" => 1440,
            _ => 0,
        };
        if minutes != 0 {
            let delta = chrono::Duration::minutes(minutes);
            let Some(start) = self.start.checked_add_signed(delta) else {
                return true;
            };
            let end = match self.end {
                Some(end) => {
                    let Some(end) = end.checked_add_signed(delta) else {
                        return true;
                    };
                    Some(end)
                }
                None => None,
            };
            self.start = start;
            self.end = end;
            self.errors[3] = None;
        } else {
            self.end = match id {
                "studio-end-add" => self.start.checked_add_signed(chrono::Duration::hours(1)),
                "studio-end-shorter" => self
                    .end
                    .and_then(|end| end.checked_sub_signed(chrono::Duration::minutes(15))),
                "studio-end-longer" => self
                    .end
                    .and_then(|end| end.checked_add_signed(chrono::Duration::minutes(15))),
                _ => None,
            };
        }
        self.errors[4] = None;
        self.sync_time_values();
        self.time_fields = formatted_time_fields(self.start, self.end);
        self.time_errors.fill(None);
        true
    }

    pub(crate) fn recipient_error(&self, index: usize, field: usize) -> Option<String> {
        (field == 1
            && self.recipients[index]
                .address
                .as_deref()
                .is_some_and(|address| !address.is_empty() && recipient_type(address).is_none()))
        .then(|| label("studio-form-recipient-address-invalid").into())
    }

    pub(crate) fn title(&self) -> &'static str {
        if self.guid.is_some() {
            label("studio-form-edit-title")
        } else {
            label("studio-form-prepare-title")
        }
    }

    pub(crate) fn confirm_label(&self) -> &'static str {
        if self.running {
            label("studio-form-saving")
        } else if self.worker_busy {
            label("studio-form-waiting")
        } else {
            label("studio-form-save")
        }
    }

    pub(crate) fn submit_state(&self) -> FormSubmitState {
        if !self.running && !self.worker_busy && self.song_part_error().is_some() {
            return FormSubmitState::Invalid;
        }
        FormSubmitState::for_form(
            self.running || self.worker_busy,
            crate::view_models::form_field::form_can_submit(&labels(), &self.values)
                && self.song_part_error().is_none()
                && (0..4).all(|index| self.time_field_error(index).is_none())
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
            split: Some("1".into()),
            ..LiveRecipient::default()
        });
        self.recipient_required
            .push([RequiredFieldState::default(); 3]);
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
            .map(|value| {
                message(
                    "studio-form-live-value-line",
                    &[
                        ("protocol", value.protocol.as_str().into()),
                        ("uri", value.uri.as_str().into()),
                    ],
                )
            })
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
                        message(
                            "studio-form-recipient-summary",
                            &[
                                ("share", row.share_text.as_str().into()),
                                (
                                    "address",
                                    row.short_address.as_deref().unwrap_or_default().into(),
                                ),
                            ],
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
        if !self.feed_payments {
            for recipient in &mut self.recipients {
                recipient.recipient_type = recipient
                    .address
                    .as_deref()
                    .and_then(recipient_type)
                    .map(str::to_owned);
            }
        }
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
                self.payment_error = Some(label("studio-form-lightning-recipient-required").into());
            }
        }
        if self.submit_state() != FormSubmitState::On
            || !self.feed_payments
                && (0..self.recipients.len()).any(|index| self.recipient_error(index, 1).is_some())
        {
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
                return Err(label("studio-form-lightning-recipient-required").into());
            }
            for recipient in &self.recipients {
                let route = recipient_route(recipient);
                if !crate::rss::value_routes::is_lightning_route(&route)
                    || recipient
                        .address
                        .as_deref()
                        .is_none_or(|address| address.trim().is_empty())
                {
                    return Err(label("studio-form-lightning-route-required").into());
                }
                if route
                    .split
                    .is_none_or(|split| !split.is_finite() || split < 0.0)
                {
                    return Err(label("studio-form-recipient-split-invalid").into());
                }
            }
            let mut block = self.payment_block.clone();
            if !crate::rss::value_routes::is_lightning_block_type(block.value_type.as_deref()) {
                return Err(label("studio-form-lightning-payments-required").into());
            }
            block.method = Some(
                if self
                    .recipients
                    .iter()
                    .any(|recipient| recipient.recipient_type.as_deref() == Some("lnaddress"))
                {
                    "lnaddress"
                } else {
                    "keysend"
                }
                .into(),
            );
            block.recipients.clone_from(&self.recipients);
            Some(block)
        };
        Ok(LiveItemFields {
            title: edited_text(self.original.title.as_ref(), &self.values[0]),
            description: edited_text(self.original.description.as_ref(), &self.values[1]),
            image: edited_text(self.original.image.as_ref(), &self.values[2]),
            start: time_text(self.original.start.as_ref(), self.start),
            end: self
                .end
                .and_then(|end| time_text(self.original.end.as_ref(), end)),
            enclosure: Some(enclosure),
            content_link: (content_link.url.is_some()
                || content_link.text.is_some()
                || self.original.content_link.as_ref() == Some(&content_link))
            .then_some(content_link),
            value,
        })
    }
}

fn time_field_example(index: usize, timestamp: i64) -> String {
    if index.is_multiple_of(2) {
        message(
            "studio-form-date-example",
            &[("example", fmt_date(timestamp).unwrap_or_default().into())],
        )
    } else {
        message(
            "studio-form-time-example",
            &[("example", fmt_time_hm(timestamp).unwrap_or_default().into())],
        )
    }
}

fn formatted_time_fields(
    start: chrono::DateTime<chrono::Utc>,
    end: Option<chrono::DateTime<chrono::Utc>>,
) -> [String; 4] {
    [
        fmt_date(start.timestamp()).unwrap_or_default(),
        fmt_time_hm(start.timestamp()).unwrap_or_default(),
        end.and_then(|end| fmt_date(end.timestamp()))
            .unwrap_or_default(),
        end.and_then(|end| fmt_time_hm(end.timestamp()))
            .unwrap_or_default(),
    ]
}

fn parse_time(text: Option<&str>) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(text?)
        .ok()
        .map(|time| time.with_timezone(&chrono::Utc))
}

fn time_text(original: Option<&String>, time: chrono::DateTime<chrono::Utc>) -> Option<String> {
    if parse_time(original.map(String::as_str)) == Some(time) {
        original.cloned()
    } else {
        Some(time.with_timezone(&chrono::Local).to_rfc3339())
    }
}

pub(crate) fn recipient_type(address: &str) -> Option<&'static str> {
    if address.len() == 66 && address.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Some("node");
    }
    let (name, host) = address.split_once('@')?;
    (!name.is_empty()
        && !host.is_empty()
        && host.contains('.')
        && !host.contains('@')
        && !address.chars().any(char::is_whitespace))
    .then_some("lnaddress")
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
    fn adr_0162_studio_song_part_formats_zero_one_and_two_percent() {
        let mut vm = StudioEditVm::new(&event(), &[], None, now().into()).unwrap();
        vm.feed_payments = false;
        for (part, expected) in [
            ("100", "Show recipients get 0 %"),
            ("99", "Show recipients get 1 %"),
            ("98", "Show recipients get 2 %"),
        ] {
            vm.song_part = part.into();
            assert_eq!(vm.song_part_result().as_deref(), Some(expected));
        }
    }

    #[test]
    fn adr_0162_studio_edit_time_messages_keep_examples_and_duration() {
        use crate::view_models::format::fmt_date_time_zone;

        let mut vm = StudioEditVm::new(&event(), &[], None, now().into()).unwrap();
        let date = fmt_date(vm.start.timestamp()).unwrap();
        let time = fmt_time_hm(vm.start.timestamp()).unwrap();
        vm.edit_time_field(0, "bad date".into());
        vm.edit_time_field(1, "bad time".into());
        assert_eq!(
            vm.time_field_error(0),
            Some(format!("Use a date such as {date}."))
        );
        assert_eq!(
            vm.time_field_error(1),
            Some(format!("Use a time such as {time}."))
        );

        assert_eq!(vm.time_text(4), "No end time");
        vm.end = Some(vm.start);
        assert_eq!(
            vm.time_text(4),
            fmt_date_time_zone(vm.start.timestamp()).unwrap()
        );
        for (minutes, duration) in [(1, "0 h 1 min"), (62, "1 h 2 min"), (120, "2 h 0 min")] {
            let end = vm.start + chrono::Duration::minutes(minutes);
            vm.end = Some(end);
            let end = fmt_date_time_zone(end.timestamp()).unwrap();
            assert_eq!(vm.time_text(4), format!("{end} ({duration})"));
        }
    }

    #[test]
    fn adr_0162_studio_edit_formats_live_values_and_payment_recipients() {
        let mut vm = StudioEditVm::new(&event(), &[], None, now().into()).unwrap();
        vm.live_values = vec![LiveValue {
            protocol: "socket.io".into(),
            uri: "https://relay.example/event".into(),
        }];
        assert_eq!(
            vm.live_value_lines(),
            ["socket.io: https://relay.example/event"]
        );
        vm.recipients = vec![LiveRecipient {
            address: Some("dj@example.com".into()),
            split: Some("1".into()),
            ..LiveRecipient::default()
        }];
        assert_eq!(vm.recipient_summaries(), ["100.0\u{a0}% · dj@example.com"]);
    }

    #[test]
    fn adr_0128_song_part_validation_defaults_and_hidden_state() {
        let item = item("2026-12-08T12:00:00Z");
        let mut vm = StudioEditVm::new(
            &event(),
            &[],
            Some(&item),
            StudioEditDefaults {
                now: now(),
                song_part: Some(75),
            },
        )
        .unwrap();
        assert_eq!(vm.song_part, "75");
        vm.feed_payments = false;
        vm.recipients = vec![LiveRecipient {
            address: Some("dj@example.com".into()),
            split: Some("1".into()),
            ..Default::default()
        }];
        vm.recipient_required = vec![[RequiredFieldState::default(); 3]];
        assert_eq!(
            vm.song_part_result().as_deref(),
            Some("Show recipients get 25 %")
        );
        for text in ["-1", "101", "9.5", "", "+90"] {
            vm.song_part = text.into();
            assert_eq!(
                vm.song_part_error().as_deref(),
                Some("Use a whole number from 0 to 100.")
            );
            assert_eq!(vm.submit_state(), FormSubmitState::Invalid);
            assert!(vm.command(7).is_none());
            assert_eq!(vm.song_part_result(), None);
            vm.feed_payments = true;
            assert_eq!(vm.song_part_error(), None);
            assert_eq!(vm.song_part_result(), None);
            assert!(vm.command(7).is_some());
            vm.running = false;
            vm.feed_payments = false;
        }
        for part in [0, 90, 100] {
            vm.song_part = part.to_string();
            assert_eq!(vm.song_part_error(), None);
            assert_eq!(
                vm.song_part_result(),
                Some(format!("Show recipients get {} %", 100 - part))
            );
            assert!(vm.command(7).is_some());
            vm.running = false;
        }
        assert_eq!(
            StudioEditVm::new(&event(), &[], None, now().into())
                .unwrap()
                .song_part,
            "90"
        );
    }

    #[test]
    fn adr_0123_date_field_moves_both_instants_and_keeps_the_draft() {
        let mut item = item("2026-12-08T12:00:00Z");
        item.fields.end = Some("2026-12-08T14:00:00Z".into());
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now().into()).unwrap();
        let start = vm.start;
        let end = vm.end.unwrap();
        vm.edit_time_field(0, "2026-12-15".into());
        assert_eq!(vm.start - start, chrono::Duration::days(7));
        assert_eq!(vm.end.unwrap() - end, chrono::Duration::days(7));
        assert_eq!(vm.time_fields[0], "2026-12-15");
        vm.blur_time_field(0);
        assert_eq!(vm.time_fields[0], fmt_date(vm.start.timestamp()).unwrap());
        vm.step_time("studio-start-later");
        assert_eq!(
            vm.time_fields[1],
            fmt_time_hm(vm.start.timestamp()).unwrap()
        );
    }

    #[test]
    fn adr_0123_invalid_time_fields_block_commands_and_keep_the_text() {
        let item = item("2026-12-08T12:00:00Z");
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now().into()).unwrap();
        vm.edit_time_field(2, "2026-12-07".into());
        assert_eq!(
            vm.time_field_error(3).as_deref(),
            Some("The end must be after the start.")
        );
        assert!(vm.command(7).is_none());
        vm.step_time("studio-end-none");
        for (index, text, error) in [
            (0, "bad date", "Use a date such as"),
            (1, "bad time", "Use a time such as"),
        ] {
            vm.edit_time_field(index, text.into());
            vm.blur_time_field(index);
            assert_eq!(vm.time_fields[index], text);
            assert!(vm.time_field_error(index).unwrap().starts_with(error));
            assert!(vm.command(7).is_none());
            vm.step_time("studio-start-later");
        }
    }

    #[test]
    fn adr_0123_unchanged_date_and_minute_fields_keep_original_instants() {
        let mut item = item("2026-12-08T07:00:34-05:00");
        item.fields.end = Some("2026-12-08T09:00:34-05:00".into());
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now().into()).unwrap();
        for index in 0..4 {
            vm.edit_time_field(index, vm.time_fields[index].clone());
        }
        let Some(StudioCommand::Change { fields, .. }) = vm.command(7) else {
            panic!("a change command");
        };
        assert_eq!(fields.start, FieldPatch::Keep);
        assert_eq!(fields.end, FieldPatch::Keep);
    }

    #[test]
    fn adr_0123_optional_end_fields_create_and_clear_an_end() {
        for (index, text) in [(2, "2026-12-09"), (3, "14:00")] {
            let mut item = item("2026-12-08T12:00:00Z");
            item.fields.end = None;
            let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now().into()).unwrap();
            assert!(vm.time_fields[2..].iter().all(String::is_empty));
            vm.edit_time_field(index, text.into());
            assert!(vm.end.is_some());
            vm.blur_time_field(5 - index);
            assert!(vm.time_fields[2..].iter().all(|text| !text.is_empty()));
            vm.edit_time_field(2, String::new());
            vm.blur_time_field(2);
            assert!(vm.time_fields[2].is_empty());
            vm.edit_time_field(3, String::new());
            assert_eq!(vm.end, None);
            assert!(vm.time_fields[2..].iter().all(String::is_empty));
        }
    }

    #[test]
    fn adr_0123_prepare_defaults_use_latest_start_and_first_feed_payments() {
        let first = StudioEditVm::new(&event(), &[], None, now().into()).unwrap();
        assert_eq!(first.values[0], "My show");
        assert_eq!(
            first.start,
            "2026-12-08T12:15:00Z"
                .parse::<chrono::DateTime<chrono::Utc>>()
                .unwrap()
        );
        assert!(first.end.is_none());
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
        let vm = StudioEditVm::new(&event(), &items, None, now().into()).unwrap();
        assert_eq!(vm.values[1], "Description");
        assert_eq!(vm.values[2], latest.fields.image.clone().unwrap());
        assert_eq!(vm.end.unwrap() - vm.start, chrono::Duration::hours(1));
        let mut no_end = latest.clone();
        no_end.fields.end = None;
        assert!(StudioEditVm::new(&event(), &[no_end], None, now().into())
            .unwrap()
            .end
            .is_none());
        assert_eq!(vm.values[5], "https://example.org/stream");
        assert_eq!(vm.values[6], "audio/mpeg");
        assert_eq!(vm.values[7], "https://example.org/show");
        assert_eq!(vm.values[8], "Show page");
        assert!(!vm.feed_payments);
        assert_eq!(vm.recipients, latest.fields.value.unwrap().recipients);
        let exact = StudioEditVm::new(
            &event(),
            &[],
            None,
            "2026-12-08T12:15:00Z"
                .parse::<chrono::DateTime<chrono::Utc>>()
                .unwrap()
                .into(),
        )
        .unwrap();
        assert_eq!(
            exact.start,
            "2026-12-08T12:30:00Z"
                .parse::<chrono::DateTime<chrono::Utc>>()
                .unwrap()
        );
        let mut unnamed = event();
        unnamed.label = None;
        assert!(StudioEditVm::new(&unnamed, &items, None, now().into())
            .unwrap()
            .values[0]
            .is_empty());
    }

    #[test]
    fn adr_0123_edit_sends_keep_clear_and_set_and_preserves_event_values() {
        let item = item("2026-12-08T12:00:00Z");
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now().into()).unwrap();
        assert_eq!(vm.live_values, item.live_values);
        vm.values[0] = "New title".into();
        vm.values[1].clear();
        vm.step_time("studio-end-none");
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
    fn adr_0123_recipient_types_and_block_method_follow_addresses() {
        for (addresses, method) in [
            (vec!["alice@example.com".to_owned()], "lnaddress"),
            (vec!["a".repeat(66)], "keysend"),
            (
                vec!["alice@example.com".to_owned(), "A".repeat(66)],
                "lnaddress",
            ),
        ] {
            let mut item = item("2026-12-08T12:00:00Z");
            item.fields.value = Some(LiveItemValue {
                value_type: Some("lightning".into()),
                method: Some("wrong".into()),
                recipients: addresses
                    .iter()
                    .map(|address| LiveRecipient {
                        address: Some(address.clone()),
                        recipient_type: Some("wrong".into()),
                        split: Some("1".into()),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            });
            let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now().into()).unwrap();
            for (recipient, address) in vm.recipients.iter().zip(&addresses) {
                assert_eq!(recipient.address.as_ref(), Some(address));
                assert_eq!(recipient.recipient_type.as_deref(), recipient_type(address));
            }
            let routes = vm.payment_routes();
            assert!(!routes.groups.is_empty());
            let StudioCommand::Change { fields, .. } = vm.command(7).unwrap() else {
                panic!("edit command")
            };
            let FieldPatch::Set(block) = fields.value else {
                panic!("payment block")
            };
            assert_eq!(block.method.as_deref(), Some(method));
            vm.running = false;
            vm.recipients[0].address = Some("abc".into());
            assert!(vm.command(7).is_none());
            assert_eq!(vm.recipient_error(0, 1).as_deref(), Some("Use a lightning address (name@host) or a node key (66 hexadecimal characters)."));
        }
        assert_eq!(recipient_type("alice@example.com"), Some("lnaddress"));
        assert_eq!(recipient_type(&"a".repeat(66)), Some("node"));
        for address in [
            "abc",
            "a@host",
            "@example.com",
            "a@@example.com",
            "a b@example.com",
        ] {
            assert_eq!(recipient_type(address), None);
        }
    }

    #[test]
    fn adr_0123_time_steps_preserve_length_and_patch_instants() {
        let item = item("2026-12-08T07:00:00-05:00");
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now().into()).unwrap();
        assert_eq!(
            patch(&item.fields, vm.fields().unwrap()).start,
            FieldPatch::Keep
        );
        for (id, minutes) in [
            ("studio-start-day-before", -1440),
            ("studio-start-earlier", -15),
            ("studio-start-later", 15),
            ("studio-start-next-day", 1440),
        ] {
            let old_start = vm.start;
            let old_end = vm.end.unwrap();
            assert!(vm.step_time(id));
            assert_eq!(vm.start - old_start, chrono::Duration::minutes(minutes));
            assert_eq!(
                vm.end.unwrap() - old_end,
                chrono::Duration::minutes(minutes)
            );
        }
        vm.step_time("studio-start-later");
        let FieldPatch::Set(start) = patch(&item.fields, vm.fields().unwrap()).start else {
            panic!("changed start")
        };
        assert_eq!(parse_time(Some(&start)), Some(vm.start));
        for _ in 0..3 {
            vm.step_time("studio-end-shorter");
        }
        assert_eq!(vm.end.unwrap() - vm.start, chrono::Duration::minutes(15));
        assert!(!vm.time_actions(4)[0].2);
        assert!(!vm.step_time("studio-end-shorter"));
        vm.step_time("studio-end-none");
        assert_eq!(
            patch(&item.fields, vm.fields().unwrap()).end,
            FieldPatch::Clear
        );
        assert_eq!(vm.time_text(4), "No end time");
        vm.step_time("studio-end-add");
        assert_eq!(vm.end.unwrap() - vm.start, chrono::Duration::hours(1));
        vm.step_time("studio-end-longer");
        assert_eq!(vm.end.unwrap() - vm.start, chrono::Duration::minutes(75));
        vm.worker_busy = true;
        assert!(!vm.step_time("studio-start-later"));
        let mut invalid = item.clone();
        invalid.fields.start = Some("invalid".into());
        assert_eq!(
            StudioEditVm::new(&event(), &[], Some(&invalid), now().into())
                .unwrap()
                .start,
            StudioEditVm::new(&event(), &[], None, now().into())
                .unwrap()
                .start
        );
    }

    #[test]
    fn adr_0123_required_fields_and_studio_refusals_have_field_error_lines() {
        let mut vm = StudioEditVm::new(&event(), &[], None, now().into()).unwrap();
        vm.values[0].clear();
        assert_eq!(vm.submit_state(), FormSubmitState::LooksOff);
        assert!(vm.command(7).is_none());
        for index in [0, 5] {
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
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now().into()).unwrap();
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
        let mut vm = StudioEditVm::new(&event(), &[], Some(&item), now().into()).unwrap();
        assert_eq!(vm.submit_state(), FormSubmitState::LooksOff);
        assert!(vm.command(7).is_none());
        assert_eq!(vm.first_missing_recipient(), Some((0, 1)));
        assert!(!vm.recipient_missing(0, 0));
        for field in 1..3 {
            assert!(vm.recipient_required[0][field].is_missing(""));
        }
    }
    #[test]
    fn adr_0123_recipient_edits_keep_required_state_and_worker_availability_together() {
        let mut vm = StudioEditVm::new(&event(), &[], None, now().into()).unwrap();
        vm.add_recipient();
        assert_eq!(vm.recipients.len(), 1);
        assert_eq!(vm.recipient_required.len(), 1);
        assert_eq!(vm.recipients[0].recipient_type.as_deref(), None);
        assert_eq!(vm.recipients[0].split.as_deref(), Some("1"));
        vm.feed_payments = false;
        assert_eq!(vm.first_missing_recipient(), Some((0, 1)));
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
