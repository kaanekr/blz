use crate::types::{GameMode, LiveGameSnapshot};

/// `now` milisaniyedir. Bkz. scanSession.ts.
///
/// Kaçan tek bir HTTP yoklaması maç sınırı değildir. Açılışta asla maç uydurma.
pub fn scan_session(last: Option<&LiveGameSnapshot>, next: LiveGameSnapshot, now: f64, queue: Option<GameMode>) -> LiveGameSnapshot {
    if next.connected && !next.active_champion.is_empty() && next.players.iter().any(|p| p.is_active_player) {
        let same = last.is_some_and(|l| l.active_champion == next.active_champion && next.game_time >= l.game_time - 30.0);
        let mayhem = queue == Some(GameMode::AramMayhem) || (same && last.is_some_and(|l| l.game_mode == GameMode::AramMayhem));
        return if mayhem && matches!(next.game_mode, GameMode::Aram | GameMode::Unknown) {
            LiveGameSnapshot {
                game_mode: GameMode::AramMayhem,
                ..next
            }
        } else {
            next
        };
    }
    let Some(last) = last.filter(|l| l.connected) else {
        return next;
    };
    if !next.active_champion.is_empty() && next.active_champion != last.active_champion {
        return next;
    }
    let stale_since = last.stale_since.unwrap_or(now);
    if !next.game_window_open && now - stale_since >= 5000.0 {
        return next;
    }
    LiveGameSnapshot {
        stale_since: Some(stale_since),
        game_window_open: next.game_window_open,
        error: next.error,
        ..last.clone()
    }
}
