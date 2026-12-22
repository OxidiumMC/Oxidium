//! Core-integrated pre-mutation `AntiCheat` engine for Oxidium.
//!
//! Designed for the synchronous server hot path:
//! - Zero global locks (state is strictly per-player).
//! - Zero per-packet heap allocations (all inputs, verdicts, and history rings live on the stack).
//! - Validates actions *before* authoritative world or player state is mutated.

use serde::{Deserialize, Serialize};

/// Number of validated position snapshots kept per player for lag-history inspection.
pub const HISTORY_RING_CAPACITY: usize = 16;

/// Number of distinct check categories tracked in per-player telemetry.
pub const CHECK_KIND_COUNT: usize = 10;

/// Category of `AntiCheat` invariant evaluated on an incoming player action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CheckKind {
    PacketBurst = 0,
    InvalidCoordinates = 1,
    InvalidRotation = 2,
    MovementSpeed = 3,
    VerticalAscent = 4,
    GroundSpoof = 5,
    CombatReach = 6,
    CombatRate = 7,
    BlockReach = 8,
    BlockActionRate = 9,
}

impl CheckKind {
    #[must_use]
    pub const fn as_index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::PacketBurst => "packet_burst",
            Self::InvalidCoordinates => "invalid_coordinates",
            Self::InvalidRotation => "invalid_rotation",
            Self::MovementSpeed => "movement_speed",
            Self::VerticalAscent => "vertical_ascent",
            Self::GroundSpoof => "ground_spoof",
            Self::CombatReach => "combat_reach",
            Self::CombatRate => "combat_rate",
            Self::BlockReach => "block_reach",
            Self::BlockActionRate => "block_action_rate",
        }
    }
}

/// Recommended enforcement response when a check triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionPolicy {
    LogOnly,
    CancelOrSetback,
    Kick,
}

/// Structured violation payload returned without heap allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Violation {
    pub kind: CheckKind,
    pub severity: u16,
    pub total_vl: u32,
    pub recommended_action: ActionPolicy,
}

/// Non-fatal state sanitization applied before commit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Adjustment {
    ClampLook { yaw: f32, pitch: f32 },
    SnapPosition { x: f64, y: f64, z: f64 },
}

/// Pre-mutation verdict returned synchronously on the packet hot path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CheckVerdict {
    Allow,
    Adjust {
        adjustment: Adjustment,
        violation: Option<Violation>,
    },
    Reject(Violation),
}

impl CheckVerdict {
    #[must_use]
    pub const fn is_rejected(self) -> bool {
        matches!(self, Self::Reject(_))
    }
}

/// Immutable runtime configuration for `AntiCheat` checks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AntiCheatConfig {
    pub enabled: bool,
    pub enforce_setback: bool,
    pub max_packets_per_tick: u16,
    pub max_horizontal_step_blocks: f64,
    pub max_vertical_ascent_blocks: f64,
    pub max_consecutive_air_ascent_ticks: u16,
    pub extra_entity_reach_buffer: f64,
    pub max_attacks_per_second: u16,
    pub extra_block_reach_buffer: f64,
    pub max_block_actions_per_second: u16,
    pub vl_decay_per_tick: u16,
    pub vl_kick_threshold: u32,
    pub teleport_grace_ticks: u16,
    pub velocity_grace_ticks: u16,
}

impl Default for AntiCheatConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            enforce_setback: true,
            max_packets_per_tick: 64,
            // Generous single-step ceiling to eliminate vanilla lag/speed-effect false positives
            // while blocking teleport/blink/extreme speed exploits before state commit.
            max_horizontal_step_blocks: 10.0,
            max_vertical_ascent_blocks: 3.5,
            max_consecutive_air_ascent_ticks: 16,
            extra_entity_reach_buffer: 1.5,
            max_attacks_per_second: 25,
            extra_block_reach_buffer: 1.5,
            max_block_actions_per_second: 40,
            vl_decay_per_tick: 1,
            vl_kick_threshold: 250,
            teleport_grace_ticks: 10,
            velocity_grace_ticks: 15,
        }
    }
}

/// Stack-allocated movement observation passed before mutating `Entity::pos`.
#[derive(Debug, Clone, Copy)]
pub struct MovementContext {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub yaw: Option<f32>,
    pub pitch: Option<f32>,
    pub on_ground: bool,
    pub was_on_ground: bool,
    pub allow_flying: bool,
    pub is_flying: bool,
    pub is_gliding: bool,
    pub is_spectator: bool,
    pub is_creative: bool,
    pub in_liquid: bool,
    pub on_climbable: bool,
    pub has_levitation: bool,
    pub is_auto_spin_attack: bool,
    pub speed_multiplier: f64,
}

/// Stack-allocated combat interaction observation passed before applying damage.
#[derive(Debug, Clone, Copy)]
pub struct CombatContext {
    pub eye_pos: [f64; 3],
    pub target_min: [f64; 3],
    pub target_max: [f64; 3],
    pub base_entity_reach: f64,
    pub is_creative: bool,
}

/// Stack-allocated block placement/digging observation passed before mutating blocks.
#[derive(Debug, Clone, Copy)]
pub struct BlockInteractContext {
    pub eye_pos: [f64; 3],
    pub block_pos: [i32; 3],
    pub base_block_reach: f64,
    pub is_creative: bool,
}

/// Single validated position snapshot stored in the fixed-size player history ring.
#[derive(Debug, Clone, Copy, Default)]
pub struct PositionSample {
    pub tick: u64,
    pub pos: [f64; 3],
    pub on_ground: bool,
}

/// Snapshot of per-player `AntiCheat` counters for diagnostics and metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AntiCheatTelemetry {
    pub total_checks: u64,
    pub total_rejects: u64,
    pub total_adjusts: u64,
    pub violation_level: u32,
    pub per_check_violations: [u64; CHECK_KIND_COUNT],
}

/// Strictly per-player `AntiCheat` state with zero heap allocations.
#[derive(Debug, Clone)]
pub struct PlayerAntiCheatState {
    tick: u64,
    last_valid_pos: [f64; 3],
    has_last_pos: bool,
    grace_ticks_remaining: u16,
    air_ascent_streak: u16,
    packets_this_tick: u16,
    rate_window_start_tick: u64,
    attacks_in_window: u16,
    block_actions_in_window: u16,
    violation_level: u32,
    total_checks: u64,
    total_rejects: u64,
    total_adjusts: u64,
    per_check_violations: [u64; CHECK_KIND_COUNT],
    history: [PositionSample; HISTORY_RING_CAPACITY],
    history_cursor: usize,
    history_len: usize,
}

impl Default for PlayerAntiCheatState {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerAntiCheatState {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            tick: 0,
            last_valid_pos: [0.0; 3],
            has_last_pos: false,
            grace_ticks_remaining: 20,
            air_ascent_streak: 0,
            packets_this_tick: 0,
            rate_window_start_tick: 0,
            attacks_in_window: 0,
            block_actions_in_window: 0,
            violation_level: 0,
            total_checks: 0,
            total_rejects: 0,
            total_adjusts: 0,
            per_check_violations: [0; CHECK_KIND_COUNT],
            history: [PositionSample {
                tick: 0,
                pos: [0.0; 3],
                on_ground: false,
            }; HISTORY_RING_CAPACITY],
            history_cursor: 0,
            history_len: 0,
        }
    }

    /// Advances the per-player clock by one server tick (20 TPS), decaying VL and resetting windows.
    pub const fn on_tick(&mut self, config: &AntiCheatConfig) {
        self.tick = self.tick.wrapping_add(1);
        self.packets_this_tick = 0;
        if self.grace_ticks_remaining > 0 {
            self.grace_ticks_remaining -= 1;
        }
        if self.tick.wrapping_sub(self.rate_window_start_tick) >= 20 {
            self.rate_window_start_tick = self.tick;
            self.attacks_in_window = 0;
            self.block_actions_in_window = 0;
        }
        self.violation_level = self
            .violation_level
            .saturating_sub(config.vl_decay_per_tick as u32);
    }

    /// Grants movement grace ticks after legitimate server teleports, knockback, or piston pushes.
    pub fn grant_grace_ticks(&mut self, ticks: u16) {
        self.grace_ticks_remaining = self.grace_ticks_remaining.max(ticks);
        self.air_ascent_streak = 0;
    }

    /// Synchronizes the last authoritative position after a server teleport or respawn.
    pub fn reset_position(&mut self, pos: [f64; 3], grace_ticks: u16) {
        self.last_valid_pos = pos;
        self.has_last_pos = true;
        self.grant_grace_ticks(grace_ticks);
        self.record_history(pos, false);
    }

    /// Validates per-tick inbound packet burst count.
    #[must_use]
    pub const fn check_packet_burst(&mut self, config: &AntiCheatConfig) -> CheckVerdict {
        if !config.enabled {
            return CheckVerdict::Allow;
        }
        self.total_checks = self.total_checks.wrapping_add(1);
        self.packets_this_tick = self.packets_this_tick.saturating_add(1);
        if self.packets_this_tick > config.max_packets_per_tick {
            let violation = self.record_violation(config, CheckKind::PacketBurst, 10);
            return CheckVerdict::Reject(violation);
        }
        CheckVerdict::Allow
    }

    /// Validates a player movement packet synchronously *before* mutating `Entity::pos`.
    #[must_use]
    pub fn check_movement(
        &mut self,
        config: &AntiCheatConfig,
        ctx: &MovementContext,
    ) -> CheckVerdict {
        if !config.enabled {
            return CheckVerdict::Allow;
        }
        self.total_checks = self.total_checks.wrapping_add(1);

        // 1. Finite coordinate and rotation sanity (always enforced, even during grace).
        if !is_finite_vec3(ctx.to) || !is_finite_vec3(ctx.from) {
            let violation =
                self.record_violation_with_policy(config, CheckKind::InvalidCoordinates, 50, ActionPolicy::Kick);
            return CheckVerdict::Reject(violation);
        }
        if ctx.yaw.is_some_and(|y| !y.is_finite()) || ctx.pitch.is_some_and(|p| !p.is_finite()) {
            let violation =
                self.record_violation_with_policy(config, CheckKind::InvalidRotation, 50, ActionPolicy::Kick);
            return CheckVerdict::Reject(violation);
        }

        // Pitch slightly outside [-90, 90] is sanitized via Adjust instead of hard kick.
        if let Some(pitch) = ctx.pitch
            && !(-90.001..=90.001).contains(&pitch)
        {
            let violation = self.record_violation(config, CheckKind::InvalidRotation, 15);
            self.total_adjusts = self.total_adjusts.wrapping_add(1);
            return CheckVerdict::Adjust {
                adjustment: Adjustment::ClampLook {
                    yaw: ctx.yaw.unwrap_or(0.0),
                    pitch: pitch.clamp(-90.0, 90.0),
                },
                violation: Some(violation),
            };
        }

        // 2. Exemptions for privileged or server-driven motion states.
        let movement_exempt = ctx.is_spectator
            || ctx.is_creative
            || ctx.allow_flying
            || ctx.is_flying
            || ctx.is_gliding
            || ctx.is_auto_spin_attack
            || self.grace_ticks_remaining > 0;

        let dx = ctx.to[0] - ctx.from[0];
        let dy = ctx.to[1] - ctx.from[1];
        let dz = ctx.to[2] - ctx.from[2];
        let horiz_sq = dx * dx + dz * dz;

        if movement_exempt {
            self.air_ascent_streak = 0;
        } else {
            let speed_scale = ctx.speed_multiplier.clamp(1.0, 4.0);
            let max_horiz = config.max_horizontal_step_blocks * speed_scale;
            if horiz_sq > max_horiz * max_horiz {
                let violation = self.record_violation(config, CheckKind::MovementSpeed, 25);
                return CheckVerdict::Reject(violation);
            }

            let vertical_exempt = ctx.in_liquid || ctx.on_climbable || ctx.has_levitation;
            if vertical_exempt {
                self.air_ascent_streak = 0;
            } else {
                if dy > config.max_vertical_ascent_blocks {
                    let violation = self.record_violation(config, CheckKind::VerticalAscent, 30);
                    return CheckVerdict::Reject(violation);
                }

                if !ctx.on_ground && dy > 0.05 {
                    self.air_ascent_streak = self.air_ascent_streak.saturating_add(1);
                    if self.air_ascent_streak > config.max_consecutive_air_ascent_ticks {
                        let violation =
                            self.record_violation(config, CheckKind::VerticalAscent, 20);
                        return CheckVerdict::Reject(violation);
                    }
                } else if ctx.on_ground || dy <= 0.0 {
                    self.air_ascent_streak = 0;
                }
            }
        }

        self.last_valid_pos = ctx.to;
        self.has_last_pos = true;
        self.record_history(ctx.to, ctx.on_ground);
        CheckVerdict::Allow
    }

    /// Validates an entity attack packet synchronously *before* dealing damage.
    #[must_use]
    pub fn check_combat(&mut self, config: &AntiCheatConfig, ctx: &CombatContext) -> CheckVerdict {
        if !config.enabled {
            return CheckVerdict::Allow;
        }
        self.total_checks = self.total_checks.wrapping_add(1);

        if !is_finite_vec3(ctx.eye_pos)
            || !is_finite_vec3(ctx.target_min)
            || !is_finite_vec3(ctx.target_max)
        {
            let violation = self.record_violation(config, CheckKind::CombatReach, 25);
            return CheckVerdict::Reject(violation);
        }

        self.attacks_in_window = self.attacks_in_window.saturating_add(1);
        if self.attacks_in_window > config.max_attacks_per_second {
            let violation = self.record_violation(config, CheckKind::CombatRate, 15);
            return CheckVerdict::Reject(violation);
        }

        let max_reach = ctx.base_entity_reach
            + config.extra_entity_reach_buffer
            + if ctx.is_creative { 1.0 } else { 0.0 };
        let dist_sq = point_to_aabb_dist_sq(ctx.eye_pos, ctx.target_min, ctx.target_max);
        if dist_sq > max_reach * max_reach {
            let violation = self.record_violation(config, CheckKind::CombatReach, 20);
            return CheckVerdict::Reject(violation);
        }

        CheckVerdict::Allow
    }

    /// Validates block placement or digging synchronously *before* mutating the world.
    #[must_use]
    pub fn check_block_interaction(
        &mut self,
        config: &AntiCheatConfig,
        ctx: &BlockInteractContext,
    ) -> CheckVerdict {
        if !config.enabled {
            return CheckVerdict::Allow;
        }
        self.total_checks = self.total_checks.wrapping_add(1);

        if !is_finite_vec3(ctx.eye_pos) {
            let violation = self.record_violation(config, CheckKind::BlockReach, 20);
            return CheckVerdict::Reject(violation);
        }

        self.block_actions_in_window = self.block_actions_in_window.saturating_add(1);
        if self.block_actions_in_window > config.max_block_actions_per_second {
            let violation = self.record_violation(config, CheckKind::BlockActionRate, 15);
            return CheckVerdict::Reject(violation);
        }

        let min = [
            f64::from(ctx.block_pos[0]),
            f64::from(ctx.block_pos[1]),
            f64::from(ctx.block_pos[2]),
        ];
        let max = [min[0] + 1.0, min[1] + 1.0, min[2] + 1.0];
        let max_reach = ctx.base_block_reach
            + config.extra_block_reach_buffer
            + if ctx.is_creative { 1.0 } else { 0.0 };
        let dist_sq = point_to_aabb_dist_sq(ctx.eye_pos, min, max);
        if dist_sq > max_reach * max_reach {
            let violation = self.record_violation(config, CheckKind::BlockReach, 15);
            return CheckVerdict::Reject(violation);
        }

        CheckVerdict::Allow
    }

    #[must_use]
    pub const fn telemetry(&self) -> AntiCheatTelemetry {
        AntiCheatTelemetry {
            total_checks: self.total_checks,
            total_rejects: self.total_rejects,
            total_adjusts: self.total_adjusts,
            violation_level: self.violation_level,
            per_check_violations: self.per_check_violations,
        }
    }

    #[must_use]
    pub const fn recent_history_len(&self) -> usize {
        self.history_len
    }

    #[must_use]
    pub const fn last_valid_pos(&self) -> Option<[f64; 3]> {
        if self.has_last_pos {
            Some(self.last_valid_pos)
        } else {
            None
        }
    }

    const fn record_history(&mut self, pos: [f64; 3], on_ground: bool) {
        self.history[self.history_cursor] = PositionSample {
            tick: self.tick,
            pos,
            on_ground,
        };
        self.history_cursor = (self.history_cursor + 1) % HISTORY_RING_CAPACITY;
        if self.history_len < HISTORY_RING_CAPACITY {
            self.history_len += 1;
        }
    }

    const fn record_violation(
        &mut self,
        config: &AntiCheatConfig,
        kind: CheckKind,
        severity: u16,
    ) -> Violation {
        let total = self.violation_level.saturating_add(severity as u32);
        let policy = if total >= config.vl_kick_threshold {
            ActionPolicy::Kick
        } else if config.enforce_setback {
            ActionPolicy::CancelOrSetback
        } else {
            ActionPolicy::LogOnly
        };
        self.record_violation_with_policy(config, kind, severity, policy)
    }

    const fn record_violation_with_policy(
        &mut self,
        _config: &AntiCheatConfig,
        kind: CheckKind,
        severity: u16,
        recommended_action: ActionPolicy,
    ) -> Violation {
        self.violation_level = self.violation_level.saturating_add(severity as u32);
        self.total_rejects = self.total_rejects.wrapping_add(1);
        let idx = kind.as_index();
        self.per_check_violations[idx] = self.per_check_violations[idx].wrapping_add(1);
        Violation {
            kind,
            severity,
            total_vl: self.violation_level,
            recommended_action,
        }
    }
}

#[inline]
const fn is_finite_vec3(v: [f64; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

/// Exact Euclidean squared distance from `point` to axis-aligned box `[min, max]`.
#[inline]
#[must_use]
pub fn point_to_aabb_dist_sq(point: [f64; 3], min: [f64; 3], max: [f64; 3]) -> f64 {
    let dx = (min[0] - point[0]).max(0.0).max(point[0] - max[0]);
    let dy = (min[1] - point[1]).max(0.0).max(point[1] - max[1]);
    let dz = (min[2] - point[2]).max(0.0).max(point[2] - max[2]);
    dx * dx + dy * dy + dz * dz
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_move(from: [f64; 3], to: [f64; 3], on_ground: bool) -> MovementContext {
        MovementContext {
            from,
            to,
            yaw: Some(0.0),
            pitch: Some(0.0),
            on_ground,
            was_on_ground: on_ground,
            allow_flying: false,
            is_flying: false,
            is_gliding: false,
            is_spectator: false,
            is_creative: false,
            in_liquid: false,
            on_climbable: false,
            has_levitation: false,
            is_auto_spin_attack: false,
            speed_multiplier: 1.0,
        }
    }

    fn post_grace_state(config: &AntiCheatConfig) -> PlayerAntiCheatState {
        let mut state = PlayerAntiCheatState::new();
        for _ in 0..25 {
            state.on_tick(config);
        }
        state
    }

    #[test]
    fn vanilla_sprint_jump_trace_has_zero_false_positives() {
        let config = AntiCheatConfig::default();
        let mut state = post_grace_state(&config);
        let mut pos: [f64; 3] = [0.0, 64.0, 0.0];
        // Realistic vanilla sprint-jump arc: 6 rising ticks then 6 falling ticks, repeated 20 times.
        let dy_arc: [f64; 12] = [
            0.42, 0.33, 0.25, 0.16, 0.08, 0.003, -0.078, -0.155, -0.23, -0.30, -0.37, -0.44,
        ];
        for _cycle in 0..20 {
            for (step, &dy) in dy_arc.iter().enumerate() {
                state.on_tick(&config);
                let next = [pos[0] + 0.34, (pos[1] + dy).max(64.0), pos[2] + 0.12];
                let on_ground = step == dy_arc.len() - 1;
                let verdict = state.check_movement(&config, &base_move(pos, next, on_ground));
                assert_eq!(verdict, CheckVerdict::Allow);
                pos = next;
            }
        }
        assert_eq!(state.telemetry().total_rejects, 0);
        assert_eq!(state.recent_history_len(), HISTORY_RING_CAPACITY);
    }

    #[test]
    fn teleport_hack_is_rejected_before_mutation_unless_in_grace_window() {
        let config = AntiCheatConfig::default();
        let mut state = post_grace_state(&config);

        let illegal = base_move([0.0, 64.0, 0.0], [25.0, 64.0, 0.0], true);
        let verdict = state.check_movement(&config, &illegal);
        assert!(matches!(
            verdict,
            CheckVerdict::Reject(Violation {
                kind: CheckKind::MovementSpeed,
                ..
            })
        ));
        assert!(state.last_valid_pos().is_none());

        // After server teleport grace, large single-tick displacement is accepted cleanly.
        state.reset_position([25.0, 64.0, 0.0], config.teleport_grace_ticks);
        let post_tp = base_move([25.0, 64.0, 0.0], [40.0, 64.0, 0.0], true);
        assert_eq!(state.check_movement(&config, &post_tp), CheckVerdict::Allow);
    }

    #[test]
    fn sustained_fly_ascent_triggers_vertical_check_while_creative_and_levitation_pass() {
        let config = AntiCheatConfig::default();
        let mut state = post_grace_state(&config);
        let mut y = 64.0;
        let mut rejected = false;
        for _ in 0..25 {
            state.on_tick(&config);
            let next_y = y + 0.2;
            let verdict = state.check_movement(
                &config,
                &base_move([0.0, y, 0.0], [0.0, next_y, 0.0], false),
            );
            if matches!(
                verdict,
                CheckVerdict::Reject(Violation {
                    kind: CheckKind::VerticalAscent,
                    ..
                })
            ) {
                rejected = true;
                break;
            }
            y = next_y;
        }
        assert!(rejected, "sustained air ascent without flight must be rejected");

        // Levitation and creative flight must never trigger VerticalAscent.
        let mut creative_state = post_grace_state(&config);
        for step in 0..30 {
            creative_state.on_tick(&config);
            let mut m = base_move(
                [0.0, 64.0 + f64::from(step), 0.0],
                [0.0, 65.0 + f64::from(step), 0.0],
                false,
            );
            m.has_levitation = step % 2 == 0;
            m.is_flying = step % 2 == 1;
            assert_eq!(
                creative_state.check_movement(&config, &m),
                CheckVerdict::Allow
            );
        }
    }

    #[test]
    fn out_of_range_pitch_adjusts_and_nan_kicks() {
        let config = AntiCheatConfig::default();
        let mut state = post_grace_state(&config);

        let mut bad_pitch = base_move([0.0, 64.0, 0.0], [0.1, 64.0, 0.0], true);
        bad_pitch.pitch = Some(135.0);
        assert!(matches!(
            state.check_movement(&config, &bad_pitch),
            CheckVerdict::Adjust {
                adjustment: Adjustment::ClampLook { pitch, .. },
                ..
            } if (pitch - 90.0).abs() < f32::EPSILON
        ));

        let nan_move = base_move([0.0, 64.0, 0.0], [f64::NAN, 64.0, 0.0], true);
        assert!(matches!(
            state.check_movement(&config, &nan_move),
            CheckVerdict::Reject(Violation {
                kind: CheckKind::InvalidCoordinates,
                recommended_action: ActionPolicy::Kick,
                ..
            })
        ));
    }

    #[test]
    fn combat_reach_and_rate_boundaries_work_and_reset_each_second() {
        let config = AntiCheatConfig::default();
        let mut state = post_grace_state(&config);

        // Target AABB 4.0 blocks away from eyes: survival base 3.0 + buffer 1.5 = 4.5 -> allowed.
        let valid_hit = CombatContext {
            eye_pos: [0.0, 65.62, 0.0],
            target_min: [4.0, 64.0, -0.3],
            target_max: [4.6, 65.8, 0.3],
            base_entity_reach: 3.0,
            is_creative: false,
        };
        assert_eq!(state.check_combat(&config, &valid_hit), CheckVerdict::Allow);

        // Target 6.0 blocks away -> rejected with CombatReach.
        let far_hit = CombatContext {
            target_min: [6.0, 64.0, -0.3],
            target_max: [6.6, 65.8, 0.3],
            ..valid_hit
        };
        assert!(matches!(
            state.check_combat(&config, &far_hit),
            CheckVerdict::Reject(Violation {
                kind: CheckKind::CombatReach,
                ..
            })
        ));

        // Exceed CPS limit in one window -> rejected, then allowed again after 20 ticks.
        let mut hit_rejected = false;
        for _ in 0..=config.max_attacks_per_second {
            if matches!(
                state.check_combat(&config, &valid_hit),
                CheckVerdict::Reject(Violation {
                    kind: CheckKind::CombatRate,
                    ..
                })
            ) {
                hit_rejected = true;
                break;
            }
        }
        assert!(hit_rejected);
        for _ in 0..20 {
            state.on_tick(&config);
        }
        assert_eq!(state.check_combat(&config, &valid_hit), CheckVerdict::Allow);
    }

    #[test]
    fn block_reach_and_packet_burst_boundaries() {
        let config = AntiCheatConfig::default();
        let mut state = post_grace_state(&config);

        let valid_block = BlockInteractContext {
            eye_pos: [0.5, 65.62, 0.5],
            block_pos: [4, 65, 0],
            base_block_reach: 4.5,
            is_creative: false,
        };
        assert_eq!(
            state.check_block_interaction(&config, &valid_block),
            CheckVerdict::Allow
        );

        let far_block = BlockInteractContext {
            block_pos: [12, 65, 0],
            ..valid_block
        };
        assert!(matches!(
            state.check_block_interaction(&config, &far_block),
            CheckVerdict::Reject(Violation {
                kind: CheckKind::BlockReach,
                ..
            })
        ));

        for _ in 0..config.max_packets_per_tick {
            assert_eq!(state.check_packet_burst(&config), CheckVerdict::Allow);
        }
        assert!(matches!(
            state.check_packet_burst(&config),
            CheckVerdict::Reject(Violation {
                kind: CheckKind::PacketBurst,
                ..
            })
        ));
    }
}
