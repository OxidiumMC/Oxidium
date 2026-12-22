//! Low-overhead, lock-free server observability metrics for Oxidium.
//!
//! Hot-path recording (`record_tick_nanos`, `record_anticheat_*`,
//! `record_native_plugin_blocked`) performs only relaxed atomic operations with
//! zero heap allocations and zero mutexes. Percentile calculation (`p50/p95/p99`)
//! and Prometheus/JSON formatting run strictly off the tick hot path when
//! queried by operators or exporters.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};

/// Rolling tick history capacity (200 ticks = 10 seconds at 20 TPS).
pub const TICK_WINDOW_LEN: usize = 200;

/// Threshold above which a tick exceeds the 20 TPS budget (50 ms in nanoseconds).
pub const SLOW_TICK_THRESHOLD_NANOS: u64 = 50_000_000;

/// Lock-free server telemetry and performance counter registry.
pub struct ServerMetrics {
    tick_ring_nanos: [AtomicU64; TICK_WINDOW_LEN],
    total_ticks: AtomicU64,
    slow_ticks_over_50ms: AtomicU64,
    anticheat_violations: AtomicU64,
    anticheat_rejections: AtomicU64,
    anticheat_kicks: AtomicU64,
    native_plugins_blocked: AtomicU64,
}

impl Default for ServerMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl ServerMetrics {
    /// Creates a zero-initialized lock-free metrics registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            tick_ring_nanos: [const { AtomicU64::new(0) }; TICK_WINDOW_LEN],
            total_ticks: AtomicU64::new(0),
            slow_ticks_over_50ms: AtomicU64::new(0),
            anticheat_violations: AtomicU64::new(0),
            anticheat_rejections: AtomicU64::new(0),
            anticheat_kicks: AtomicU64::new(0),
            native_plugins_blocked: AtomicU64::new(0),
        }
    }

    /// Records a single tick duration in nanoseconds (lock-free, zero allocations).
    #[inline]
    pub fn record_tick_nanos(&self, duration_nanos: u64) {
        let seq = self.total_ticks.fetch_add(1, Ordering::Relaxed);
        let slot = (seq as usize) % TICK_WINDOW_LEN;
        self.tick_ring_nanos[slot].store(duration_nanos, Ordering::Relaxed);
        if duration_nanos > SLOW_TICK_THRESHOLD_NANOS {
            self.slow_ticks_over_50ms.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Records an `AntiCheat` violation event (`rejected` if the action was blocked, `kicked` if player disconnected).
    #[inline]
    pub fn record_anticheat_event(&self, rejected: bool, kicked: bool) {
        self.anticheat_violations.fetch_add(1, Ordering::Relaxed);
        if rejected {
            self.anticheat_rejections.fetch_add(1, Ordering::Relaxed);
        }
        if kicked {
            self.anticheat_kicks.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Increments the counter of untrusted native shared libraries blocked before `dlopen`/`LoadLibrary`.
    #[inline]
    pub fn record_native_plugin_blocked(&self) {
        self.native_plugins_blocked.fetch_add(1, Ordering::Relaxed);
    }

    /// Computes a point-in-time snapshot including rolling MSPT percentiles and TPS.
    #[must_use]
    pub fn snapshot(&self) -> MetricsSnapshot {
        let total_ticks = self.total_ticks.load(Ordering::Relaxed);
        let sample_count = (total_ticks as usize).min(TICK_WINDOW_LEN);
        let mut samples = [0u64; TICK_WINDOW_LEN];
        for (dst, src) in samples
            .iter_mut()
            .zip(self.tick_ring_nanos.iter())
            .take(sample_count)
        {
            *dst = src.load(Ordering::Relaxed);
        }
        let slice = &mut samples[..sample_count];
        slice.sort_unstable();

        let (mean_ms, p50_ms, p95_ms, p99_ms, max_ms, effective_tps) = if sample_count == 0 {
            (0.0, 0.0, 0.0, 0.0, 0.0, 20.0)
        } else {
            let sum_ns: u128 = slice.iter().map(|&v| u128::from(v)).sum();
            let mean_ms = (sum_ns as f64 / sample_count as f64) / 1_000_000.0;
            let p50_ms = percentile_ns(slice, 0.50) as f64 / 1_000_000.0;
            let p95_ms = percentile_ns(slice, 0.95) as f64 / 1_000_000.0;
            let p99_ms = percentile_ns(slice, 0.99) as f64 / 1_000_000.0;
            let max_ms = slice[sample_count - 1] as f64 / 1_000_000.0;
            let effective_tps = if mean_ms <= 50.0 {
                20.0
            } else {
                (1000.0 / mean_ms).min(20.0)
            };
            (mean_ms, p50_ms, p95_ms, p99_ms, max_ms, effective_tps)
        };

        MetricsSnapshot {
            total_ticks,
            slow_ticks_over_50ms: self.slow_ticks_over_50ms.load(Ordering::Relaxed),
            window_samples: sample_count,
            mspt_mean_ms: mean_ms,
            mspt_p50_ms: p50_ms,
            mspt_p95_ms: p95_ms,
            mspt_p99_ms: p99_ms,
            mspt_max_ms: max_ms,
            effective_tps,
            anticheat_violations: self.anticheat_violations.load(Ordering::Relaxed),
            anticheat_rejections: self.anticheat_rejections.load(Ordering::Relaxed),
            anticheat_kicks: self.anticheat_kicks.load(Ordering::Relaxed),
            native_plugins_blocked: self.native_plugins_blocked.load(Ordering::Relaxed),
        }
    }

    /// Formats the current metrics snapshot in Prometheus text exposition format (0.0.4).
    #[must_use]
    pub fn render_prometheus(&self) -> String {
        self.snapshot().to_prometheus()
    }
}

/// Serializable point-in-time server observability snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricsSnapshot {
    pub total_ticks: u64,
    pub slow_ticks_over_50ms: u64,
    pub window_samples: usize,
    pub mspt_mean_ms: f64,
    pub mspt_p50_ms: f64,
    pub mspt_p95_ms: f64,
    pub mspt_p99_ms: f64,
    pub mspt_max_ms: f64,
    pub effective_tps: f64,
    pub anticheat_violations: u64,
    pub anticheat_rejections: u64,
    pub anticheat_kicks: u64,
    pub native_plugins_blocked: u64,
}

impl MetricsSnapshot {
    /// Formats this snapshot in Prometheus text exposition format (0.0.4).
    #[must_use]
    pub fn to_prometheus(&self) -> String {
        let mut out = String::with_capacity(1024);
        let _ = writeln!(
            out,
            "# HELP oxidium_ticks_total Total server ticks executed.\n\
             # TYPE oxidium_ticks_total counter\n\
             oxidium_ticks_total {}\n\
             # HELP oxidium_slow_ticks_total Total ticks exceeding the 50ms budget.\n\
             # TYPE oxidium_slow_ticks_total counter\n\
             oxidium_slow_ticks_total {}\n\
             # HELP oxidium_tps Effective rolling ticks per second (capped at 20.0).\n\
             # TYPE oxidium_tps gauge\n\
             oxidium_tps {:.3}\n\
             # HELP oxidium_tick_duration_ms Rolling tick duration in milliseconds.\n\
             # TYPE oxidium_tick_duration_ms gauge\n\
             oxidium_tick_duration_ms{{stat=\"mean\"}} {:.4}\n\
             oxidium_tick_duration_ms{{quantile=\"0.5\"}} {:.4}\n\
             oxidium_tick_duration_ms{{quantile=\"0.95\"}} {:.4}\n\
             oxidium_tick_duration_ms{{quantile=\"0.99\"}} {:.4}\n\
             oxidium_tick_duration_ms{{stat=\"max\"}} {:.4}\n\
             # HELP oxidium_anticheat_violations_total Total AntiCheat violations detected.\n\
             # TYPE oxidium_anticheat_violations_total counter\n\
             oxidium_anticheat_violations_total {}\n\
             # HELP oxidium_anticheat_rejections_total Total player actions rejected pre-mutation.\n\
             # TYPE oxidium_anticheat_rejections_total counter\n\
             oxidium_anticheat_rejections_total {}\n\
             # HELP oxidium_anticheat_kicks_total Total players disconnected by AntiCheat.\n\
             # TYPE oxidium_anticheat_kicks_total counter\n\
             oxidium_anticheat_kicks_total {}\n\
             # HELP oxidium_native_plugins_blocked_total Native shared libraries blocked before load.\n\
             # TYPE oxidium_native_plugins_blocked_total counter\n\
             oxidium_native_plugins_blocked_total {}",
            self.total_ticks,
            self.slow_ticks_over_50ms,
            self.effective_tps,
            self.mspt_mean_ms,
            self.mspt_p50_ms,
            self.mspt_p95_ms,
            self.mspt_p99_ms,
            self.mspt_max_ms,
            self.anticheat_violations,
            self.anticheat_rejections,
            self.anticheat_kicks,
            self.native_plugins_blocked,
        );
        out
    }
}

fn percentile_ns(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_metrics_snapshot_reports_nominal_20_tps() {
        let metrics = ServerMetrics::new();
        let snap = metrics.snapshot();
        assert_eq!(snap.total_ticks, 0);
        assert_eq!(snap.window_samples, 0);
        assert!((snap.effective_tps - 20.0).abs() < f64::EPSILON);
    }

    #[test]
    fn rolling_window_computes_exact_percentiles_and_slow_ticks() {
        let metrics = ServerMetrics::new();
        // Record 100 ticks: 1ms..=100ms
        for ms in 1u64..=100 {
            metrics.record_tick_nanos(ms * 1_000_000);
        }
        let snap = metrics.snapshot();
        assert_eq!(snap.total_ticks, 100);
        assert_eq!(snap.window_samples, 100);
        assert_eq!(snap.slow_ticks_over_50ms, 50); // 51..=100
        assert!((snap.mspt_mean_ms - 50.5).abs() < 0.01);
        assert!((snap.mspt_p50_ms - 51.0).abs() <= 1.0);
        assert!((snap.mspt_p95_ms - 95.0).abs() <= 1.0);
        assert!((snap.mspt_p99_ms - 99.0).abs() <= 1.0);
        assert!((snap.mspt_max_ms - 100.0).abs() < 0.01);
        // 1000 / 50.5 ~= 19.802 TPS
        assert!(snap.effective_tps < 20.0 && snap.effective_tps > 19.7);
    }

    #[test]
    fn ring_buffer_wraps_cleanly_after_window_capacity() {
        let metrics = ServerMetrics::new();
        for _ in 0..TICK_WINDOW_LEN {
            metrics.record_tick_nanos(80_000_000);
        }
        for _ in 0..TICK_WINDOW_LEN {
            metrics.record_tick_nanos(2_000_000);
        }
        let snap = metrics.snapshot();
        assert_eq!(snap.total_ticks, (TICK_WINDOW_LEN * 2) as u64);
        assert_eq!(snap.window_samples, TICK_WINDOW_LEN);
        assert_eq!(snap.slow_ticks_over_50ms, TICK_WINDOW_LEN as u64);
        assert!((snap.mspt_mean_ms - 2.0).abs() < 0.001);
        assert!((snap.effective_tps - 20.0).abs() < 0.001);
    }

    #[test]
    fn counters_and_prometheus_rendering_are_well_formed() {
        let metrics = ServerMetrics::new();
        metrics.record_tick_nanos(3_500_000);
        metrics.record_anticheat_event(true, false);
        metrics.record_anticheat_event(true, true);
        metrics.record_native_plugin_blocked();

        let prom = metrics.render_prometheus();
        assert!(prom.contains("oxidium_ticks_total 1"));
        assert!(prom.contains("oxidium_anticheat_violations_total 2"));
        assert!(prom.contains("oxidium_anticheat_rejections_total 2"));
        assert!(prom.contains("oxidium_anticheat_kicks_total 1"));
        assert!(prom.contains("oxidium_native_plugins_blocked_total 1"));
        assert!(prom.contains("oxidium_tick_duration_ms{quantile=\"0.99\"} 3.5000"));
    }
}
