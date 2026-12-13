//! Self-contained portable single-executable bundler, verifier, and cache extractor.
//!
//! Distinguishes compiled application package directories (`ApplicationPackageManifest`)
//! from portable standalone `.exe` artifacts (`artifact_kind = "portable_single_exe"`):
//!
//! Layout of a packed portable executable:
//! ```text
//! [ host executable bytes ]
//! [ payload_bytes: u32_le(index_json_len) | index_json_utf8 | raw_file_bytes... ]
//! [ 60-byte trailer: u64_le(payload_len) | [u8; 32] payload_sha256 | u32_le(schema_version) | b"DOOFUS_PORTABLE1" ]
//! ```
//!
//! Any byte tamper in the payload, index, or footer fails closed before extraction.
//! Extracted verified assets live in a read-only cache root while runtime user state
//! (`runtime-snapshot.json`, user configs) stays in a separate external user-data directory.

use crate::load_and_validate_application_package_dir;
use doofus_ucm::sha256_hex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

pub const PORTABLE_BUNDLE_MAGIC: &[u8; 16] = b"DOOFUS_PORTABLE1";
pub const PORTABLE_BUNDLE_SCHEMA_VERSION: u32 = 1;
pub const PORTABLE_FOOTER_BYTES: usize = 60;
pub const MAX_PORTABLE_BUNDLE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortableBundleFileEntry {
    pub rel_path: String,
    pub offset: u64,
    pub len: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortableBundleIndex {
    pub schema_version: u32,
    pub app_id: String,
    pub name: String,
    pub version: String,
    pub theme_id: String,
    pub cache_fingerprint: String,
    pub host_binary_sha256: String,
    pub user_data_separation: String,
    pub unavoidable_os_dependencies: Vec<String>,
    pub files: Vec<PortableBundleFileEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortableExeProvenance {
    pub schema_version: u32,
    pub artifact_kind: String,
    pub app_id: String,
    pub name: String,
    pub version: String,
    pub theme_id: String,
    pub host_binary_sha256: String,
    pub bundle_payload_sha256: String,
    pub output_exe_sha256: String,
    pub output_exe_bytes: u64,
    pub embedded_file_count: usize,
    pub user_data_separation: String,
    pub unavoidable_os_dependencies: Vec<String>,
}

/// Default Windows / OS system dependencies documented for portable single-exe releases.
pub fn documented_portable_os_dependencies() -> Vec<String> {
    if cfg!(windows) {
        vec![
            "Windows 10/11 system DLLs (kernel32, user32, gdi32, advapi32, shell32, ole32, bcrypt, ws2_32)".into(),
            "OS display/GPU driver (OpenGL / WGPU Vulkan / DXGI) for native window presentation (software fallback supported headless)".into(),
            "OS WASAPI audio driver when hardware audio playback is enabled".into(),
            "Static CRT when compiled with RUSTFLAGS=\"-C target-feature=+crt-static\"; otherwise MSVC VCRUNTIME140.dll".into(),
        ]
    } else {
        vec![
            "OS C runtime + windowing/display libraries (X11/Wayland/AppKit)".into(),
            "OS audio backend (ALSA/PulseAudio/CoreAudio) when hardware audio is enabled".into(),
        ]
    }
}

/// Bundle a validated compiled application package + its resolved compiled theme
/// into a self-contained portable executable binary with SHA-256 provenance.
pub fn pack_portable_single_exe(
    host_exe_path: &Path,
    package_dir: &Path,
    output_exe_path: &Path,
) -> Result<PortableExeProvenance, String> {
    let (mut manifest, app_ir) = load_and_validate_application_package_dir(package_dir)?;

    let raw_host = fs::read(host_exe_path).map_err(|e| {
        format!(
            "Failed reading host binary '{}': {e}",
            host_exe_path.display()
        )
    })?;
    let host_bytes = strip_existing_portable_trailer(&raw_host)?;
    let host_sha256 = sha256_hex(host_bytes);

    let resolved_theme = resolve_theme_dir_for_pack(package_dir, &manifest.theme_package_path)
        .ok_or_else(|| {
            format!(
                "Could not resolve theme_package_path '{}' from package '{}'.",
                manifest.theme_package_path,
                package_dir.display()
            )
        })?;

    let mut embedded_files = BTreeMap::<String, Vec<u8>>::new();
    collect_dir_files(package_dir, "", &mut embedded_files)?;
    collect_dir_files(&resolved_theme, "bundled_theme", &mut embedded_files)?;

    // Rewrite manifest's theme path to point cleanly at the bundled theme inside the archive.
    // (`app-manifest.json` itself is validated separately and is not part of `file_digests`.)
    manifest.theme_package_path = "bundled_theme".into();
    let rewritten_manifest = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    embedded_files.insert("app-manifest.json".into(), rewritten_manifest);

    let mut blob = Vec::new();
    let mut entries = Vec::with_capacity(embedded_files.len());
    for (rel_path, bytes) in embedded_files {
        validate_safe_rel_path(&rel_path)?;
        let offset = blob.len() as u64;
        let len = bytes.len() as u64;
        let sha256 = sha256_hex(&bytes);
        blob.extend_from_slice(&bytes);
        entries.push(PortableBundleFileEntry {
            rel_path,
            offset,
            len,
            sha256,
        });
    }

    let user_data_separation =
        "External DOOFUSDOCK_USER_DATA_DIR / --user-data-dir (bundle cache remains read-only)"
            .to_owned();
    let unavoidable_os_deps = documented_portable_os_dependencies();

    let index = PortableBundleIndex {
        schema_version: PORTABLE_BUNDLE_SCHEMA_VERSION,
        app_id: manifest.app_id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        theme_id: app_ir.theme_id.clone(),
        cache_fingerprint: manifest.cache_fingerprint.clone(),
        host_binary_sha256: host_sha256.clone(),
        user_data_separation: user_data_separation.clone(),
        unavoidable_os_dependencies: unavoidable_os_deps.clone(),
        files: entries,
    };
    let index_bytes = serde_json::to_vec(&index).map_err(|e| e.to_string())?;
    let index_len_u32 = u32::try_from(index_bytes.len())
        .map_err(|_| "Portable bundle index exceeds u32 length bound.".to_owned())?;

    let mut payload = Vec::with_capacity(4 + index_bytes.len() + blob.len());
    payload.extend_from_slice(&index_len_u32.to_le_bytes());
    payload.extend_from_slice(&index_bytes);
    payload.extend_from_slice(&blob);

    if payload.len() > MAX_PORTABLE_BUNDLE_BYTES {
        return Err(format!(
            "Portable bundle payload {} bytes exceeds MAX_PORTABLE_BUNDLE_BYTES ({MAX_PORTABLE_BUNDLE_BYTES}).",
            payload.len()
        ));
    }

    let payload_sha_hex = sha256_hex(&payload);
    let payload_sha_raw = hex_to_bytes_32(&payload_sha_hex)?;

    let mut footer = [0u8; PORTABLE_FOOTER_BYTES];
    footer[0..8].copy_from_slice(&(payload.len() as u64).to_le_bytes());
    footer[8..40].copy_from_slice(&payload_sha_raw);
    footer[40..44].copy_from_slice(&PORTABLE_BUNDLE_SCHEMA_VERSION.to_le_bytes());
    footer[44..60].copy_from_slice(PORTABLE_BUNDLE_MAGIC);

    let mut final_bytes =
        Vec::with_capacity(host_bytes.len() + payload.len() + PORTABLE_FOOTER_BYTES);
    final_bytes.extend_from_slice(host_bytes);
    final_bytes.extend_from_slice(&payload);
    final_bytes.extend_from_slice(&footer);
    let output_sha = sha256_hex(&final_bytes);
    let output_len = final_bytes.len() as u64;

    if let Some(parent) = output_exe_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_out = output_exe_path.with_extension("exe.tmp");
    {
        let mut f = fs::File::create(&tmp_out).map_err(|e| e.to_string())?;
        f.write_all(&final_bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp_out, output_exe_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_out);
        format!(
            "Failed finalizing portable executable '{}': {e}",
            output_exe_path.display()
        )
    })?;

    Ok(PortableExeProvenance {
        schema_version: PORTABLE_BUNDLE_SCHEMA_VERSION,
        artifact_kind: "portable_single_exe".into(),
        app_id: manifest.app_id,
        name: manifest.name,
        version: manifest.version,
        theme_id: app_ir.theme_id,
        host_binary_sha256: host_sha256,
        bundle_payload_sha256: payload_sha_hex,
        output_exe_sha256: output_sha,
        output_exe_bytes: output_len,
        embedded_file_count: index.files.len(),
        user_data_separation,
        unavoidable_os_dependencies: unavoidable_os_deps,
    })
}

/// Inspect an executable for an embedded `DOOFUS_PORTABLE1` bundle.
/// Returns `Ok(None)` for plain executables without the portable footer,
/// or fails closed (`Err`) on any corrupt/tampered magic, hash, or entry bounds.
pub fn inspect_portable_exe(
    exe_path: &Path,
) -> Result<Option<(PortableBundleIndex, String)>, String> {
    let raw = fs::read(exe_path)
        .map_err(|e| format!("Failed reading executable '{}': {e}", exe_path.display()))?;
    let Some((index, payload_sha, _data_slice)) = parse_and_verify_portable_bytes(&raw)? else {
        return Ok(None);
    };
    Ok(Some((index, payload_sha)))
}

/// Verify and idempotently extract a portable executable's embedded package into
/// `cache_root/<app_id>-<payload_sha12>/`.
pub fn extract_portable_exe_to_cache(
    exe_path: &Path,
    cache_root: &Path,
) -> Result<(PortableBundleIndex, PathBuf), String> {
    let raw = fs::read(exe_path)
        .map_err(|e| format!("Failed reading executable '{}': {e}", exe_path.display()))?;
    let Some((index, payload_sha, blob)) = parse_and_verify_portable_bytes(&raw)? else {
        return Err(format!(
            "Executable '{}' does not contain an embedded portable bundle.",
            exe_path.display()
        ));
    };

    let clean_id: String = index
        .app_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let short_sha = &payload_sha[..12.min(payload_sha.len())];
    let target_dir = cache_root.join(format!("{clean_id}-{short_sha}"));
    let sentinel = target_dir.join(format!(".verified-{short_sha}"));
    if sentinel.is_file() && load_and_validate_application_package_dir(&target_dir).is_ok() {
        return Ok((index, target_dir));
    }

    let staging_dir = cache_root.join(format!(".staging-{clean_id}-{short_sha}"));
    if staging_dir.exists() {
        fs::remove_dir_all(&staging_dir).map_err(|e| e.to_string())?;
    }
    fs::create_dir_all(&staging_dir).map_err(|e| e.to_string())?;

    for entry in &index.files {
        validate_safe_rel_path(&entry.rel_path)?;
        let start = entry.offset as usize;
        let end = start + entry.len as usize;
        let out_file = staging_dir.join(&entry.rel_path);
        if let Some(parent) = out_file.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&out_file, &blob[start..end]).map_err(|e| e.to_string())?;
    }

    let (_manifest, _ir) = load_and_validate_application_package_dir(&staging_dir)?;
    fs::write(
        staging_dir.join(format!(".verified-{short_sha}")),
        payload_sha.as_bytes(),
    )
    .map_err(|e| e.to_string())?;

    if target_dir.exists() {
        fs::remove_dir_all(&target_dir).map_err(|e| e.to_string())?;
    }
    fs::rename(&staging_dir, &target_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&staging_dir);
        format!("Failed committing verified bundle cache: {e}")
    })?;

    Ok((index, target_dir))
}

/// Resolve external user-data directory for portable application execution so user state
/// never writes into the read-only verified application bundle.
pub fn resolve_portable_user_data_dir(app_id: &str, cli_override: Option<&Path>) -> PathBuf {
    if let Some(dir) = cli_override {
        return dir.to_path_buf();
    }
    if let Ok(env_dir) = std::env::var("DOOFUSDOCK_USER_DATA_DIR")
        && !env_dir.trim().is_empty()
    {
        return PathBuf::from(env_dir);
    }
    let clean_id: String = app_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if let Ok(local_app) = std::env::var("LOCALAPPDATA")
        && !local_app.trim().is_empty()
    {
        return PathBuf::from(local_app)
            .join("DoofusDock")
            .join("apps")
            .join(clean_id);
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("doofusdock")
            .join("apps")
            .join(clean_id);
    }
    std::env::temp_dir()
        .join("doofusdock-user-data")
        .join(clean_id)
}

type VerifiedPortablePayload<'a> = (PortableBundleIndex, String, &'a [u8]);

fn parse_and_verify_portable_bytes(
    raw: &[u8],
) -> Result<Option<VerifiedPortablePayload<'_>>, String> {
    if raw.len() < PORTABLE_FOOTER_BYTES {
        return Ok(None);
    }
    let footer = &raw[raw.len() - PORTABLE_FOOTER_BYTES..];
    if &footer[44..60] != PORTABLE_BUNDLE_MAGIC {
        return Ok(None);
    }

    let payload_len = u64::from_le_bytes(
        footer[0..8]
            .try_into()
            .map_err(|_| "Corrupt payload_len footer".to_owned())?,
    ) as usize;
    let expected_sha = bytes_to_hex_32(&footer[8..40]);
    let schema_ver = u32::from_le_bytes(
        footer[40..44]
            .try_into()
            .map_err(|_| "Corrupt schema_version footer".to_owned())?,
    );
    if schema_ver != PORTABLE_BUNDLE_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported portable bundle schema_version {schema_ver}; expected {PORTABLE_BUNDLE_SCHEMA_VERSION}."
        ));
    }
    if !(4..=MAX_PORTABLE_BUNDLE_BYTES).contains(&payload_len)
        || payload_len + PORTABLE_FOOTER_BYTES > raw.len()
    {
        return Err("Corrupt or truncated portable bundle length in footer.".into());
    }

    let payload_start = raw.len() - PORTABLE_FOOTER_BYTES - payload_len;
    let payload = &raw[payload_start..raw.len() - PORTABLE_FOOTER_BYTES];
    let actual_sha = sha256_hex(payload);
    if actual_sha != expected_sha {
        return Err(format!(
            "Portable bundle integrity check failed (expected {expected_sha}, got {actual_sha})."
        ));
    }

    let index_len = u32::from_le_bytes(
        payload[0..4]
            .try_into()
            .map_err(|_| "Corrupt index header".to_owned())?,
    ) as usize;
    if 4 + index_len > payload.len() {
        return Err("Corrupt portable bundle index bounds.".into());
    }
    let index: PortableBundleIndex = serde_json::from_slice(&payload[4..4 + index_len])
        .map_err(|e| format!("Invalid portable bundle index JSON: {e}"))?;
    if index.schema_version != PORTABLE_BUNDLE_SCHEMA_VERSION {
        return Err("Portable bundle index schema_version mismatch.".into());
    }

    let blob = &payload[4 + index_len..];
    for entry in &index.files {
        validate_safe_rel_path(&entry.rel_path)?;
        let start = usize::try_from(entry.offset)
            .map_err(|_| format!("Offset overflow on '{}'", entry.rel_path))?;
        let len = usize::try_from(entry.len)
            .map_err(|_| format!("Length overflow on '{}'", entry.rel_path))?;
        let end = start
            .checked_add(len)
            .ok_or_else(|| format!("Range overflow on '{}'", entry.rel_path))?;
        if end > blob.len() {
            return Err(format!("Truncated embedded file '{}'.", entry.rel_path));
        }
        let actual_file_sha = sha256_hex(&blob[start..end]);
        if actual_file_sha != entry.sha256 {
            return Err(format!(
                "Embedded file '{}' failed SHA-256 verification.",
                entry.rel_path
            ));
        }
    }

    Ok(Some((index, actual_sha, blob)))
}

fn strip_existing_portable_trailer(raw: &[u8]) -> Result<&[u8], String> {
    if raw.len() >= PORTABLE_FOOTER_BYTES {
        let footer = &raw[raw.len() - PORTABLE_FOOTER_BYTES..];
        if &footer[44..60] == PORTABLE_BUNDLE_MAGIC {
            let payload_len = u64::from_le_bytes(
                footer[0..8]
                    .try_into()
                    .map_err(|_| "Corrupt existing trailer".to_owned())?,
            ) as usize;
            let total_trailer = payload_len.saturating_add(PORTABLE_FOOTER_BYTES);
            if total_trailer <= raw.len() {
                return Ok(&raw[..raw.len() - total_trailer]);
            }
        }
    }
    Ok(raw)
}

fn resolve_theme_dir_for_pack(package_dir: &Path, theme_package_path: &str) -> Option<PathBuf> {
    let p = Path::new(theme_package_path);
    if p.is_absolute() && p.join("theme.json").is_file() {
        return Some(p.to_path_buf());
    }
    let rel_pkg = package_dir.join(p);
    if rel_pkg.join("theme.json").is_file() {
        return Some(rel_pkg);
    }
    if p.join("theme.json").is_file() {
        return Some(p.to_path_buf());
    }
    for anc in package_dir.ancestors() {
        let candidate = anc.join(p);
        if candidate.join("theme.json").is_file() {
            return Some(candidate);
        }
    }
    let ws = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(p);
    if ws.join("theme.json").is_file() {
        return Some(ws);
    }
    None
}

fn collect_dir_files(
    dir: &Path,
    prefix: &str,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("Failed reading '{}': {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();

    for path in entries {
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with(".verified-") || name.starts_with(".staging-") {
            continue;
        }
        let rel = if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() {
            // Do not double-nest a previously rewritten bundled_theme inside a re-pack.
            if prefix.is_empty() && name == "bundled_theme" {
                continue;
            }
            collect_dir_files(&path, &rel, out)?;
        } else if path.is_file() {
            if prefix.is_empty() && name == "portable-exe-provenance.json" {
                continue;
            }
            let bytes =
                fs::read(&path).map_err(|e| format!("Failed reading '{}': {e}", path.display()))?;
            out.insert(rel, bytes);
        }
    }
    Ok(())
}

fn validate_safe_rel_path(rel: &str) -> Result<(), String> {
    if rel.trim().is_empty() || rel.contains('\\') {
        return Err(format!("Unsafe portable archive relative path '{rel}'."));
    }
    let p = Path::new(rel);
    for comp in p.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err(format!("Path traversal blocked in archive: '{rel}'."));
        }
    }
    Ok(())
}

fn hex_to_bytes_32(hex: &str) -> Result<[u8; 32], String> {
    if hex.len() != 64 {
        return Err(format!("Expected 64-char SHA-256 hex, got {}.", hex.len()));
    }
    let mut out = [0u8; 32];
    for (i, chunk) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let s = std::str::from_utf8(chunk).map_err(|e| e.to_string())?;
        out[i] = u8::from_str_radix(s, 16).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

fn bytes_to_hex_32(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        APPLICATION_IR_SCHEMA_VERSION, ApplicationIr, ApplicationPackageManifest, LayoutIr,
        LayoutNodeSpec, LayoutSlotKind, ResponsivePolicy, write_application_package_dir,
    };
    use doofus_ucm::{ApplicationDomain, CapabilityResolutionPlan, SemanticApplicationSpec};

    fn make_temp_package_with_theme(root: &Path) -> (PathBuf, PathBuf) {
        let theme_dir = root.join("theme_src");
        fs::create_dir_all(&theme_dir).unwrap();
        let ws_theme = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("themes")
            .join("doofusdock-copper-deck");
        for entry in fs::read_dir(&ws_theme).unwrap().flatten() {
            let p = entry.path();
            if p.is_file() {
                fs::copy(&p, theme_dir.join(entry.file_name())).unwrap();
            }
        }

        let pkg_dir = root.join("app_pkg");
        let app_ir = ApplicationIr {
            schema_version: APPLICATION_IR_SCHEMA_VERSION,
            app_id: "portable-test-app".into(),
            name: "Portable Test".into(),
            version: "0.1.0".into(),
            theme_id: "doofusdock-copper-deck".into(),
            layout_ir: LayoutIr {
                schema_version: 1,
                layout_id: "l1".into(),
                workspace_title: "Main".into(),
                reference_dimensions: [800, 600],
                source_sha256: String::new(),
                evidence: vec![],
                root: LayoutNodeSpec {
                    id: "main".into(),
                    kind: LayoutSlotKind::Panel,
                    orientation: None,
                    weights: vec![],
                    title: Some("Main".into()),
                    panel_id: Some("main".into()),
                    semantic_region_id: None,
                    responsive: ResponsivePolicy::default(),
                    children: vec![],
                },
            },
            semantic_spec: SemanticApplicationSpec {
                schema_version: 1,
                app_id: "portable-test-app".into(),
                inferred_domain: ApplicationDomain::Dashboard,
                declared_domain: None,
                subdomain: None,
                secondary_domains: vec![],
                domain_confidence: 0.9,
                purpose: "Test".into(),
                regions: vec![],
                components: vec![],
                actions: vec![],
                workflows: vec![],
                ambiguities: vec![],
                evidence_ledger: doofus_ucm::EvidenceLedger::default(),
            },
            capability_plan: CapabilityResolutionPlan {
                app_id: "portable-test-app".into(),
                target_toolkit: "egui".into(),
                resolutions: vec![],
                ordered_steps: vec![],
                unresolved_gaps: vec![],
                restricted_requirements: vec![],
            },
            state_fields: vec![],
            state_machines: vec![],
            commands: vec![],
            bindings: vec![],
            data_flow_nodes: vec![],
            data_flow_edges: vec![],
            events: vec![],
            permissions: vec![],
            provenance: vec![],
            screenshot_ir: None,
        };
        let mut manifest = ApplicationPackageManifest::default_paths(
            "portable-test-app",
            "Portable Test",
            "0.1.0",
            &theme_dir.to_string_lossy(),
            "fp-portable",
        );
        let urne = crate::project_application_ir_to_urne(&app_ir).unwrap();
        write_application_package_dir(&pkg_dir, &mut manifest, &app_ir, &urne, None).unwrap();

        let fake_host = root.join("fake_host.exe");
        fs::write(&fake_host, b"MZ_FAKE_HOST_STUB_BINARY_0123456789").unwrap();
        (pkg_dir, fake_host)
    }

    #[test]
    fn pack_inspect_extract_is_idempotent_and_fails_closed_on_tamper() {
        let root =
            std::env::temp_dir().join(format!("doofus_portable_unit_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let (pkg_dir, fake_host) = make_temp_package_with_theme(&root);
        let out_exe = root.join("dist").join("portable-test-app.exe");

        let prov1 = pack_portable_single_exe(&fake_host, &pkg_dir, &out_exe).unwrap();
        let prov2 = pack_portable_single_exe(&out_exe, &pkg_dir, &out_exe).unwrap();
        assert_eq!(prov1.bundle_payload_sha256, prov2.bundle_payload_sha256);
        assert_eq!(prov1.output_exe_sha256, prov2.output_exe_sha256);
        assert_eq!(prov1.artifact_kind, "portable_single_exe");
        assert!(inspect_portable_exe(&fake_host).unwrap().is_none());

        let (idx, sha) = inspect_portable_exe(&out_exe).unwrap().unwrap();
        assert_eq!(sha, prov1.bundle_payload_sha256);
        assert_eq!(idx.app_id, "portable-test-app");
        assert!(
            idx.files
                .iter()
                .any(|f| f.rel_path == "bundled_theme/theme.json")
        );

        let cache = root.join("cache");
        let (_, extracted) = extract_portable_exe_to_cache(&out_exe, &cache).unwrap();
        let (_, extracted_again) = extract_portable_exe_to_cache(&out_exe, &cache).unwrap();
        assert_eq!(extracted, extracted_again);
        let (reloaded_manifest, _) = load_and_validate_application_package_dir(&extracted).unwrap();
        assert_eq!(reloaded_manifest.theme_package_path, "bundled_theme");

        // 1-byte tamper in payload must fail closed.
        let mut tampered = fs::read(&out_exe).unwrap();
        let tamper_pos = tampered.len() - PORTABLE_FOOTER_BYTES - 10;
        tampered[tamper_pos] ^= 0xFF;
        let tampered_exe = root.join("tampered.exe");
        fs::write(&tampered_exe, &tampered).unwrap();
        assert!(inspect_portable_exe(&tampered_exe).is_err());
        assert!(extract_portable_exe_to_cache(&tampered_exe, &cache).is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
