//! Oxidium plugin security boundary, trust-tier policy, SHA-256 allowlist
//! verification, and out-of-process isolated worker IPC framing.
//!
//! Design goals (ADR-006 / `PLUGIN_SYSTEM.md` / `THREAT_MODEL.md`):
//! 1. **WASM (`PluginTrustTier::Wasm`)** is the default sandboxed plugin tier.
//! 2. **In-process native shared libraries (`PluginTrustTier::NativeTrusted`)**
//!    are **disabled by default** (`native_trusted_enabled = false`) and require
//!    both explicit opt-in and exact per-binary SHA-256 pinning *before*
//!    `dlopen` / `LoadLibrary` can run static constructors (`#[ctor]` / `DllMain`).
//! 3. **Out-of-process native workers (`PluginTrustTier::NativeIsolated`)** have
//!    strict resource budgets and bounded IPC message framing ready for OS-level
//!    sandboxing (Linux namespaces/seccomp/Landlock, Windows Job Objects).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::{self, Write as _};
use std::path::Path;
use subtle::ConstantTimeEq;

/// Default per-plugin WASM memory ceiling (MiB).
pub const DEFAULT_WASM_MAX_MEMORY_MB: u64 = 256;

/// Default maximum plugin artifact size read during pre-load verification (64 MiB).
pub const DEFAULT_MAX_PLUGIN_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Trust tier assigned to a plugin loader / runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluginTrustTier {
    /// Default sandboxed WebAssembly component runtime (Wasmtime + WASI).
    Wasm,
    /// Out-of-process sandboxed native worker speaking bounded IPC.
    NativeIsolated,
    /// In-process native shared library (`.dll` / `.so` / `.dylib`).
    /// Full address-space access; disabled by default.
    NativeTrusted,
}

/// An explicitly allowlisted in-process native plugin binary pinned by SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedNativePlugin {
    /// Human-readable label shown in audit logs.
    pub label: String,
    /// Lowercase or uppercase 64-character hexadecimal SHA-256 digest.
    pub sha256: String,
    /// Optional capability tags approved for this binary.
    #[serde(default)]
    pub allowed_capabilities: Vec<String>,
}

/// Central plugin security policy evaluated *before* instantiating any plugin loader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSecurityPolicy {
    /// Whether sandboxed WASM plugins may load (default: `true`).
    pub wasm_enabled: bool,
    /// Default per-plugin WASM memory limit in MiB (default: `256`).
    pub default_wasm_max_memory_mb: u64,
    /// Whether in-process native shared libraries (`.dll`/`.so`/`.dylib`) are
    /// allowed to load at all (default: `false` — default-deny).
    pub native_trusted_enabled: bool,
    /// When `native_trusted_enabled` is `true`, require every native binary to
    /// match an exact SHA-256 entry in `trusted_native_plugins` (default: `true`).
    pub require_sha256_pinning_for_native: bool,
    /// Allowlist of SHA-256 hashes approved for in-process native loading.
    pub trusted_native_plugins: Vec<TrustedNativePlugin>,
    /// Hard cap on artifact file size read during verification to prevent OOM `DoS`.
    pub max_plugin_file_bytes: u64,
}

impl Default for PluginSecurityPolicy {
    fn default() -> Self {
        Self {
            wasm_enabled: true,
            default_wasm_max_memory_mb: DEFAULT_WASM_MAX_MEMORY_MB,
            native_trusted_enabled: false,
            require_sha256_pinning_for_native: true,
            trusted_native_plugins: Vec::new(),
            max_plugin_file_bytes: DEFAULT_MAX_PLUGIN_FILE_BYTES,
        }
    }
}

impl PluginSecurityPolicy {
    /// Builds a policy from flat configuration flags and SHA-256 hash strings.
    #[must_use]
    pub fn from_native_allowlist(
        native_trusted_enabled: bool,
        trusted_hashes: &[String],
        default_wasm_max_memory_mb: Option<u64>,
    ) -> Self {
        let trusted_native_plugins = trusted_hashes
            .iter()
            .enumerate()
            .filter_map(|(idx, raw)| {
                let trimmed = raw.trim();
                (!trimmed.is_empty()).then(|| TrustedNativePlugin {
                    label: format!("allowlist[{idx}]"),
                    sha256: trimmed.to_ascii_lowercase(),
                    allowed_capabilities: Vec::new(),
                })
            })
            .collect();
        Self {
            default_wasm_max_memory_mb: default_wasm_max_memory_mb
                .unwrap_or(DEFAULT_WASM_MAX_MEMORY_MB),
            native_trusted_enabled,
            trusted_native_plugins,
            ..Self::default()
        }
    }

    /// Evaluates raw plugin artifact bytes against the security policy.
    #[must_use]
    pub fn evaluate_bytes(&self, tier: PluginTrustTier, bytes: &[u8]) -> PluginLoadDecision {
        let size = bytes.len() as u64;
        if size > self.max_plugin_file_bytes {
            return PluginLoadDecision::Deny(SecurityDenialReason::FileTooLarge {
                size_bytes: size,
                max_bytes: self.max_plugin_file_bytes,
            });
        }
        let sha256 = compute_sha256_hex(bytes);
        self.evaluate_digest(tier, sha256)
    }

    /// Evaluates a plugin file on disk *before* any loader opens or maps it.
    #[must_use]
    pub fn evaluate_file(&self, tier: PluginTrustTier, path: &Path) -> PluginLoadDecision {
        // Fast-path deny disabled tiers before touching disk.
        match tier {
            PluginTrustTier::Wasm if !self.wasm_enabled => {
                return PluginLoadDecision::Deny(SecurityDenialReason::WasmDisabled);
            }
            PluginTrustTier::NativeTrusted if !self.native_trusted_enabled => {
                return PluginLoadDecision::Deny(SecurityDenialReason::NativeTrustedDisabled);
            }
            PluginTrustTier::NativeTrusted
                if self.require_sha256_pinning_for_native
                    && self.trusted_native_plugins.is_empty() =>
            {
                return PluginLoadDecision::Deny(SecurityDenialReason::NativeAllowlistEmpty);
            }
            PluginTrustTier::Wasm
            | PluginTrustTier::NativeIsolated
            | PluginTrustTier::NativeTrusted => {}
        }

        match compute_file_sha256_hex(path, self.max_plugin_file_bytes) {
            Ok(sha256) => self.evaluate_digest(tier, sha256),
            Err(reason) => PluginLoadDecision::Deny(reason),
        }
    }

    fn evaluate_digest(&self, tier: PluginTrustTier, sha256: String) -> PluginLoadDecision {
        match tier {
            PluginTrustTier::Wasm => {
                if !self.wasm_enabled {
                    return PluginLoadDecision::Deny(SecurityDenialReason::WasmDisabled);
                }
                PluginLoadDecision::Allow {
                    tier,
                    sha256,
                    matched_label: None,
                }
            }
            PluginTrustTier::NativeIsolated => PluginLoadDecision::Allow {
                tier,
                sha256,
                matched_label: None,
            },
            PluginTrustTier::NativeTrusted => {
                if !self.native_trusted_enabled {
                    return PluginLoadDecision::Deny(SecurityDenialReason::NativeTrustedDisabled);
                }
                if !self.require_sha256_pinning_for_native {
                    return PluginLoadDecision::Allow {
                        tier,
                        sha256,
                        matched_label: None,
                    };
                }
                if self.trusted_native_plugins.is_empty() {
                    return PluginLoadDecision::Deny(SecurityDenialReason::NativeAllowlistEmpty);
                }
                for entry in &self.trusted_native_plugins {
                    if constant_time_sha256_hex_eq(&sha256, &entry.sha256) {
                        return PluginLoadDecision::Allow {
                            tier,
                            sha256,
                            matched_label: Some(entry.label.clone()),
                        };
                    }
                }
                PluginLoadDecision::Deny(SecurityDenialReason::NativeHashNotAllowlisted { sha256 })
            }
        }
    }
}

/// Decision returned by [`PluginSecurityPolicy`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginLoadDecision {
    /// Plugin is permitted to load under the returned trust tier and verified SHA-256.
    Allow {
        tier: PluginTrustTier,
        sha256: String,
        matched_label: Option<String>,
    },
    /// Plugin MUST NOT be passed to any loader (`dlopen`/`LoadLibrary` or Wasmtime).
    Deny(SecurityDenialReason),
}

impl PluginLoadDecision {
    /// Returns `true` if loading is allowed.
    #[must_use]
    pub const fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow { .. })
    }
}

/// Concrete reason why a plugin load was blocked by Oxidium security policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityDenialReason {
    /// WASM plugin execution is disabled by policy.
    WasmDisabled,
    /// In-process native shared libraries are disabled by default-deny policy.
    NativeTrustedDisabled,
    /// `native_trusted_enabled` was enabled, but `trusted_native_sha256` allowlist is empty.
    NativeAllowlistEmpty,
    /// Native library's SHA-256 digest is not present in the configured allowlist.
    NativeHashNotAllowlisted { sha256: String },
    /// Artifact exceeds `max_plugin_file_bytes`.
    FileTooLarge { size_bytes: u64, max_bytes: u64 },
    /// File could not be read for verification.
    IoError(String),
}

impl fmt::Display for SecurityDenialReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WasmDisabled => write!(f, "WASM plugins are disabled by Oxidium security policy"),
            Self::NativeTrustedDisabled => write!(
                f,
                "In-process native plugins are disabled by default (set `plugins.native_trusted_enabled = true` and pin the binary SHA-256 in `plugins.trusted_native_sha256` to opt in)"
            ),
            Self::NativeAllowlistEmpty => write!(
                f,
                "In-process native plugin rejected: `plugins.trusted_native_sha256` allowlist is empty"
            ),
            Self::NativeHashNotAllowlisted { sha256 } => write!(
                f,
                "In-process native plugin rejected: SHA-256 {sha256} is not in `plugins.trusted_native_sha256`"
            ),
            Self::FileTooLarge {
                size_bytes,
                max_bytes,
            } => write!(
                f,
                "Plugin artifact size ({size_bytes} bytes) exceeds security limit ({max_bytes} bytes)"
            ),
            Self::IoError(err) => {
                write!(f, "Failed to read plugin artifact for verification: {err}")
            }
        }
    }
}

/// Computes lowercase hexadecimal SHA-256 digest of `bytes`.
#[must_use]
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Computes lowercase hexadecimal SHA-256 digest of a file after enforcing `max_bytes`.
pub fn compute_file_sha256_hex(path: &Path, max_bytes: u64) -> Result<String, SecurityDenialReason> {
    let metadata =
        std::fs::metadata(path).map_err(|err| SecurityDenialReason::IoError(err.to_string()))?;
    let size_bytes = metadata.len();
    if size_bytes > max_bytes {
        return Err(SecurityDenialReason::FileTooLarge {
            size_bytes,
            max_bytes,
        });
    }
    let bytes =
        std::fs::read(path).map_err(|err| SecurityDenialReason::IoError(err.to_string()))?;
    Ok(compute_sha256_hex(&bytes))
}

/// Constant-time comparison of two 64-hex-char SHA-256 strings (case-insensitive,
/// optional `sha256:` prefix tolerated on configured entries).
#[must_use]
pub fn constant_time_sha256_hex_eq(computed_lower_hex: &str, configured: &str) -> bool {
    let stripped = configured
        .trim()
        .strip_prefix("sha256:")
        .or_else(|| configured.trim().strip_prefix("SHA256:"))
        .unwrap_or_else(|| configured.trim());
    let Some(a) = decode_sha256_hex(computed_lower_hex) else {
        return false;
    };
    let Some(b) = decode_sha256_hex(stripped) else {
        return false;
    };
    bool::from(a.ct_eq(&b))
}

fn decode_sha256_hex(hex_str: &str) -> Option<[u8; 32]> {
    let raw = hex_str.as_bytes();
    if raw.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (idx, chunk) in raw.as_chunks::<2>().0.iter().enumerate() {
        let hi = hex_nibble(chunk[0])?;
        let lo = hex_nibble(chunk[1])?;
        out[idx] = (hi << 4) | lo;
    }
    Some(out)
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Bounded IPC framing and resource budget scaffolding for out-of-process
/// `PluginTrustTier::NativeIsolated` workers.
pub mod isolated_ipc {
    use serde::{Deserialize, Serialize};

    /// 4-byte protocol magic `"OXIP"` (`Oxidium IPC`).
    pub const IPC_MAGIC: [u8; 4] = *b"OXIP";
    /// Wire format version 1.
    pub const IPC_VERSION: u16 = 1;
    /// Fixed binary header length in bytes (`4 + 2 + 1 + 1 + 4 = 12`).
    pub const IPC_HEADER_LEN: usize = 12;
    /// Default hard frame payload limit (4 MiB).
    pub const DEFAULT_MAX_IPC_FRAME_BYTES: u32 = 4 * 1024 * 1024;

    /// Message class carried in an isolated worker IPC frame.
    #[repr(u8)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum IpcMessageKind {
        Handshake = 1,
        EventDispatch = 2,
        EventResponse = 3,
        HostCall = 4,
        HostReturn = 5,
        Heartbeat = 6,
        Shutdown = 7,
    }

    impl IpcMessageKind {
        #[must_use]
        pub const fn from_u8(val: u8) -> Option<Self> {
            match val {
                1 => Some(Self::Handshake),
                2 => Some(Self::EventDispatch),
                3 => Some(Self::EventResponse),
                4 => Some(Self::HostCall),
                5 => Some(Self::HostReturn),
                6 => Some(Self::Heartbeat),
                7 => Some(Self::Shutdown),
                _ => None,
            }
        }
    }

    /// Resource budget applied to an out-of-process native worker sandbox.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct WorkerResourceBudget {
        /// Maximum virtual/RSS memory budget (MiB).
        pub max_memory_mb: u64,
        /// Soft per-tick CPU time budget (milliseconds).
        pub max_cpu_ms_per_tick: u32,
        /// Hard maximum IPC frame payload size (bytes).
        pub max_ipc_frame_bytes: u32,
        /// Whether outbound network sockets are permitted inside the sandbox.
        pub allow_network: bool,
        /// Whether writes outside the plugin's dedicated data directory are denied.
        pub allow_filesystem_write: bool,
    }

    impl Default for WorkerResourceBudget {
        fn default() -> Self {
            Self {
                max_memory_mb: 256,
                max_cpu_ms_per_tick: 10,
                max_ipc_frame_bytes: DEFAULT_MAX_IPC_FRAME_BYTES,
                allow_network: false,
                allow_filesystem_write: false,
            }
        }
    }

    /// Errors returned when encoding or decoding bounded IPC frames.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum IpcFrameError {
        TruncatedHeader,
        BadMagic([u8; 4]),
        UnsupportedVersion(u16),
        UnknownKind(u8),
        PayloadTooLarge { len: usize, max: u32 },
        LengthMismatch { expected: usize, actual: usize },
    }

    /// Encodes a bounded IPC frame with a 12-byte little-endian header.
    pub fn encode_frame(
        kind: IpcMessageKind,
        payload: &[u8],
        max_frame_bytes: u32,
    ) -> Result<Vec<u8>, IpcFrameError> {
        if payload.len() > max_frame_bytes as usize {
            return Err(IpcFrameError::PayloadTooLarge {
                len: payload.len(),
                max: max_frame_bytes,
            });
        }
        let mut buf = Vec::with_capacity(IPC_HEADER_LEN + payload.len());
        buf.extend_from_slice(&IPC_MAGIC);
        buf.extend_from_slice(&IPC_VERSION.to_le_bytes());
        buf.push(kind as u8);
        buf.push(0); // reserved flags byte
        buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        buf.extend_from_slice(payload);
        Ok(buf)
    }

    /// Decodes and validates a bounded IPC frame without allocating.
    pub fn decode_frame(
        frame: &[u8],
        max_frame_bytes: u32,
    ) -> Result<(IpcMessageKind, &[u8]), IpcFrameError> {
        if frame.len() < IPC_HEADER_LEN {
            return Err(IpcFrameError::TruncatedHeader);
        }
        let magic = [frame[0], frame[1], frame[2], frame[3]];
        if magic != IPC_MAGIC {
            return Err(IpcFrameError::BadMagic(magic));
        }
        let version = u16::from_le_bytes([frame[4], frame[5]]);
        if version != IPC_VERSION {
            return Err(IpcFrameError::UnsupportedVersion(version));
        }
        let kind = IpcMessageKind::from_u8(frame[6]).ok_or(IpcFrameError::UnknownKind(frame[6]))?;
        let payload_len = u32::from_le_bytes([frame[8], frame[9], frame[10], frame[11]]) as usize;
        if payload_len > max_frame_bytes as usize {
            return Err(IpcFrameError::PayloadTooLarge {
                len: payload_len,
                max: max_frame_bytes,
            });
        }
        let payload = &frame[IPC_HEADER_LEN..];
        if payload.len() != payload_len {
            return Err(IpcFrameError::LengthMismatch {
                expected: payload_len,
                actual: payload.len(),
            });
        }
        Ok((kind, payload))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_denies_in_process_native_and_allows_wasm() {
        let policy = PluginSecurityPolicy::default();
        assert!(!policy.native_trusted_enabled);
        assert!(policy.require_sha256_pinning_for_native);
        assert_eq!(policy.default_wasm_max_memory_mb, 256);

        let native_decision = policy.evaluate_bytes(PluginTrustTier::NativeTrusted, b"fake-dll");
        assert_eq!(
            native_decision,
            PluginLoadDecision::Deny(SecurityDenialReason::NativeTrustedDisabled)
        );

        let wasm_decision = policy.evaluate_bytes(PluginTrustTier::Wasm, b"\0asm\x01\0\0\0");
        assert!(wasm_decision.is_allowed());
    }

    #[test]
    fn opt_in_native_still_denies_empty_allowlist_and_unlisted_hash() {
        let mut policy = PluginSecurityPolicy {
            native_trusted_enabled: true,
            ..Default::default()
        };
        assert_eq!(
            policy.evaluate_bytes(PluginTrustTier::NativeTrusted, b"binary-v1"),
            PluginLoadDecision::Deny(SecurityDenialReason::NativeAllowlistEmpty)
        );

        let hash_v1 = compute_sha256_hex(b"binary-v1");
        policy.trusted_native_plugins.push(TrustedNativePlugin {
            label: "trusted-core-ext".to_string(),
            sha256: hash_v1.to_ascii_uppercase(),
            allowed_capabilities: vec![],
        });

        // Exact binary matches (case-insensitive hex).
        let allowed = policy.evaluate_bytes(PluginTrustTier::NativeTrusted, b"binary-v1");
        assert!(matches!(
            allowed,
            PluginLoadDecision::Allow {
                tier: PluginTrustTier::NativeTrusted,
                matched_label: Some(_),
                ..
            }
        ));

        // Single-byte tampered binary is denied with its computed hash reported.
        let tampered = policy.evaluate_bytes(PluginTrustTier::NativeTrusted, b"binary-v2");
        assert!(matches!(
            tampered,
            PluginLoadDecision::Deny(SecurityDenialReason::NativeHashNotAllowlisted { .. })
        ));
    }

    #[test]
    fn sha256_prefix_and_constant_time_comparison_work() {
        let digest = compute_sha256_hex(b"oxidium");
        assert_eq!(digest.len(), 64);
        assert!(constant_time_sha256_hex_eq(&digest, &digest));
        assert!(constant_time_sha256_hex_eq(
            &digest,
            &format!("sha256:{}", digest.to_ascii_uppercase())
        ));
        assert!(!constant_time_sha256_hex_eq(&digest, "not-a-valid-hash"));
        assert!(!constant_time_sha256_hex_eq(
            &digest,
            &compute_sha256_hex(b"pumpkin")
        ));
    }

    #[test]
    fn evaluate_file_verifies_disk_artifact_and_size_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("example.dll");
        std::fs::write(&path, b"signed-native-payload").unwrap();

        let digest = compute_sha256_hex(b"signed-native-payload");
        let deny_policy = PluginSecurityPolicy::default();
        assert_eq!(
            deny_policy.evaluate_file(PluginTrustTier::NativeTrusted, &path),
            PluginLoadDecision::Deny(SecurityDenialReason::NativeTrustedDisabled)
        );

        let allow_policy = PluginSecurityPolicy::from_native_allowlist(true, &[digest], Some(128));
        assert!(
            allow_policy
                .evaluate_file(PluginTrustTier::NativeTrusted, &path)
                .is_allowed()
        );

        let tiny_cap_policy = PluginSecurityPolicy {
            max_plugin_file_bytes: 4,
            ..allow_policy
        };
        assert!(matches!(
            tiny_cap_policy.evaluate_file(PluginTrustTier::NativeTrusted, &path),
            PluginLoadDecision::Deny(SecurityDenialReason::FileTooLarge {
                size_bytes: 21,
                max_bytes: 4
            })
        ));
    }

    #[test]
    fn isolated_ipc_frame_round_trip_and_validation() {
        use isolated_ipc::{
            DEFAULT_MAX_IPC_FRAME_BYTES, IpcFrameError, IpcMessageKind, WorkerResourceBudget,
            decode_frame, encode_frame,
        };

        let budget = WorkerResourceBudget::default();
        assert!(!budget.allow_network);
        assert!(!budget.allow_filesystem_write);

        let payload = b"hello-worker";
        let frame = encode_frame(
            IpcMessageKind::EventDispatch,
            payload,
            DEFAULT_MAX_IPC_FRAME_BYTES,
        )
        .unwrap();
        let (kind, decoded) = decode_frame(&frame, DEFAULT_MAX_IPC_FRAME_BYTES).unwrap();
        assert_eq!(kind, IpcMessageKind::EventDispatch);
        assert_eq!(decoded, payload);

        // Oversized payload is rejected before allocation.
        assert_eq!(
            encode_frame(IpcMessageKind::HostCall, payload, 4),
            Err(IpcFrameError::PayloadTooLarge { len: 12, max: 4 })
        );
        // Corrupted magic is rejected.
        let mut bad = frame.clone();
        bad[0] = b'X';
        assert!(matches!(
            decode_frame(&bad, DEFAULT_MAX_IPC_FRAME_BYTES),
            Err(IpcFrameError::BadMagic(_))
        ));
        // Truncated frame is rejected.
        assert_eq!(
            decode_frame(&frame[..6], DEFAULT_MAX_IPC_FRAME_BYTES),
            Err(IpcFrameError::TruncatedHeader)
        );
    }
}
