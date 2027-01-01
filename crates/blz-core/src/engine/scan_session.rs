use crate::types::{GameMode, LiveGameSnapshot};

/// `now` milisaniyedir. Bkz. scanSession.ts.
pub fn scan_session(_last: Option<&LiveGameSnapshot>, _next: LiveGameSnapshot, _now: f64, _queue: Option<GameMode>) -> LiveGameSnapshot {
    todo!()
}
