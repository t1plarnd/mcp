//! Cross-test helpers: env-var serialization and a tracing layer that
//! captures every event's fields into a shared buffer.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::Layer;

/// Tests mutate process-wide env vars (`STEAM_API_KEY`,
/// `STEAM_API_BASE_URL`). Serialize them.
pub static ENV_LOCK: Mutex<()> = Mutex::new(());

static CAPTURED: OnceLock<Mutex<Vec<HashMap<String, String>>>> = OnceLock::new();
static SUBSCRIBER_INSTALLED: OnceLock<()> = OnceLock::new();

pub fn captured_events() -> &'static Mutex<Vec<HashMap<String, String>>> {
    CAPTURED.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn install_capture_layer() {
    SUBSCRIBER_INSTALLED.get_or_init(|| {
        let layer = CaptureLayer;
        let _ = tracing_subscriber::registry().with(layer).try_init();
    });
}

struct CaptureLayer;

impl<S> Layer<S> for CaptureLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut visitor = FieldVisitor::default();
        event.record(&mut visitor);
        if let Ok(mut buf) = captured_events().lock() {
            buf.push(visitor.fields);
        }
    }
}

#[derive(Default)]
struct FieldVisitor {
    fields: HashMap<String, String>,
}

impl Visit for FieldVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        let mut s = String::new();
        let _ = write!(&mut s, "{value:?}");
        self.fields.insert(field.name().to_string(), s);
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.fields
            .insert(field.name().to_string(), value.to_string());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.fields
            .insert(field.name().to_string(), value.to_string());
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.fields
            .insert(field.name().to_string(), value.to_string());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.fields
            .insert(field.name().to_string(), value.to_string());
    }
}
