//! Window delivery of Studio worker results (ADR 0123 Decision 12).

use gpui::{Context, Window};
use tokio::sync::oneshot;

use crate::broadcast::studio::StudioFailure;
use crate::runtime::studio_live_items::{StudioCompletion, StudioResult};

pub(crate) fn present<T: 'static>(
    receiver: oneshot::Receiver<StudioCompletion>,
    window: &Window,
    cx: &mut Context<T>,
    apply: impl FnOnce(&mut T, StudioResult, std::time::SystemTime, &mut Window, &mut Context<T>)
        + 'static,
) {
    let window = window.window_handle();
    cx.spawn(async move |entity, cx| {
        let completion = receiver.await.unwrap_or_else(|_| StudioCompletion {
            result: Err(StudioFailure::LocalFailure {
                message: "The Studio worker stopped. Open HitIt again.".into(),
            }),
            at: std::time::SystemTime::now(),
        });
        let _ = window.update(cx, |_, window, cx| {
            let _ = entity.update(cx, |this, cx| {
                apply(this, completion.result, completion.at, window, cx);
                cx.notify();
            });
        });
    })
    .detach();
}
