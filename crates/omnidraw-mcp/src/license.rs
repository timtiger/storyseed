use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Tier & Feature
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseTier {
    Free,
    Pro,
}

impl Default for LicenseTier {
    fn default() -> Self {
        Self::Free
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProFeature {
    UnlimitedProjects,
    UnlimitedCompositions,
    ImportAsset,
    SaveProject,
    OpenProject,
    ExportComposition,
    Supersampling,
}

impl LicenseTier {
    pub fn allows(&self, _feature: ProFeature) -> bool {
        matches!(self, Self::Pro)
    }

    pub fn upgrade_message(feature: ProFeature) -> String {
        let name = match feature {
            ProFeature::UnlimitedProjects => "unlimited projects",
            ProFeature::UnlimitedCompositions => "unlimited compositions",
            ProFeature::ImportAsset => "import_asset",
            ProFeature::SaveProject => "save_project",
            ProFeature::OpenProject => "open_project",
            ProFeature::ExportComposition => "export_composition",
            ProFeature::Supersampling => "supersampling export",
        };
        format!("'{name}' requires OmniDraw Pro. Get your license at https://omnidraw.dev/pricing")
    }
}

// ---------------------------------------------------------------------------
// Verification result
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct VerifyResult {
    pub valid: bool,
    pub tier: LicenseTier,
    pub reason: String,
}

impl VerifyResult {
    pub fn free(reason: &str) -> Self {
        Self {
            valid: false,
            tier: LicenseTier::Free,
            reason: reason.to_string(),
        }
    }

    pub fn pro() -> Self {
        Self {
            valid: true,
            tier: LicenseTier::Pro,
            reason: "active".to_string(),
        }
    }
}

// ---------------------------------------------------------------------------
// Provider trait — implement once per payment platform
// ---------------------------------------------------------------------------

pub trait LicenseProvider: Send + Sync {
    fn name(&self) -> &str;
    fn verify(&self, key: &str) -> VerifyResult;
}

// ---------------------------------------------------------------------------
// Local license state — persisted to ~/.omnidraw/license.json
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, Default)]
struct LocalLicenseState {
    instance_id: Option<String>,
    instance_name: Option<String>,
}

fn license_state_path() -> std::path::PathBuf {
    let home = dirs_next::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    home.join(".omnidraw").join("license.json")
}

fn load_local_state() -> LocalLicenseState {
    let path = license_state_path();
    match std::fs::read_to_string(&path) {
        Ok(contents) => serde_json::from_str(&contents).unwrap_or_default(),
        Err(_) => LocalLicenseState::default(),
    }
}

fn save_local_state(state: &LocalLicenseState) {
    let path = license_state_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&path, serde_json::to_string_pretty(state).unwrap_or_default());
}

fn get_machine_name() -> String {
    hostname::get()
        .ok()
        .and_then(|h| h.into_string().ok())
        .unwrap_or_else(|| "omnidraw-instance".to_string())
}

// ---------------------------------------------------------------------------
// Creem provider — activate + validate flow
// ---------------------------------------------------------------------------

/// Creem.io license provider.
///
/// Flow:
///   1. First use: POST /v1/licenses/activate  (key + instance_name)
///      → returns instance_id, saved to ~/.omnidraw/license.json
///   2. Subsequent: POST /v1/licenses/validate  (key + instance_id)
///      → returns license status
///
/// Requires OMNIDRAW_CREEM_API_KEY env var (embedded in distribution).
pub struct CreemProvider {
    api_key: String,
    base_url: String,
}

impl CreemProvider {
    pub fn new(api_key: String, test_mode: bool) -> Self {
        let base_url = if test_mode {
            "https://test-api.creem.io/v1".to_string()
        } else {
            "https://api.creem.io/v1".to_string()
        };
        Self { api_key, base_url }
    }

    fn activate(&self, key: &str) -> Result<String, Box<dyn std::error::Error>> {
        let url = format!("{}/licenses/activate", self.base_url);
        let instance_name = get_machine_name();
        let body = serde_json::json!({
            "key": key,
            "instance_name": instance_name,
        });
        let resp: serde_json::Value = ureq::post(&url)
            .header("x-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .send_json(&body)?
            .body_mut()
            .read_json()?;

        let instance = resp.get("instance")
            .and_then(|v| {
                if v.is_array() {
                    v.as_array().and_then(|arr| arr.last())
                } else if v.is_object() {
                    Some(v)
                } else {
                    None
                }
            })
            .and_then(|inst| inst.get("id"))
            .and_then(|id| id.as_str())
            .ok_or("activate response missing instance.id")?;

        let instance_id = instance.to_string();
        let machine = get_machine_name();
        save_local_state(&LocalLicenseState {
            instance_id: Some(instance_id.clone()),
            instance_name: Some(machine),
        });

        Ok(instance_id)
    }

    fn validate(&self, key: &str, instance_id: &str) -> Result<VerifyResult, Box<dyn std::error::Error>> {
        let url = format!("{}/licenses/validate", self.base_url);
        let body = serde_json::json!({
            "key": key,
            "instance_id": instance_id,
        });
        let resp: serde_json::Value = ureq::post(&url)
            .header("x-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .send_json(&body)?
            .body_mut()
            .read_json()?;

        let status = resp.get("status").and_then(|v| v.as_str()).unwrap_or("unknown");
        match status {
            "active" => Ok(VerifyResult::pro()),
            "expired" => Ok(VerifyResult::free("license_expired")),
            "disabled" => Ok(VerifyResult::free("license_disabled")),
            "inactive" => Ok(VerifyResult::free("license_inactive")),
            other => Ok(VerifyResult::free(other)),
        }
    }
}

impl LicenseProvider for CreemProvider {
    fn name(&self) -> &str {
        "creem"
    }

    fn verify(&self, key: &str) -> VerifyResult {
        let state = load_local_state();

        let instance_id = match state.instance_id {
            Some(id) => id,
            None => {
                match self.activate(key) {
                    Ok(id) => id,
                    Err(e) => {
                        eprintln!("[omnidraw-license] creem activate error: {e}");
                        return VerifyResult::free("activation_failed");
                    }
                }
            }
        };

        match self.validate(key, &instance_id) {
            Ok(result) => result,
            Err(e) => {
                eprintln!("[omnidraw-license] creem validate error: {e}");
                // If validation fails with stored instance_id, try re-activating once
                eprintln!("[omnidraw-license] retrying with fresh activation...");
                match self.activate(key) {
                    Ok(new_id) => match self.validate(key, &new_id) {
                        Ok(result) => result,
                        Err(e2) => {
                            eprintln!("[omnidraw-license] creem retry validate error: {e2}");
                            VerifyResult::free("verification_error")
                        }
                    },
                    Err(e2) => {
                        eprintln!("[omnidraw-license] creem retry activate error: {e2}");
                        VerifyResult::free("verification_error")
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// MCP Marketplace provider (for future use)
// ---------------------------------------------------------------------------

pub struct McpMarketplaceProvider {
    pub slug: String,
}

impl LicenseProvider for McpMarketplaceProvider {
    fn name(&self) -> &str {
        "mcp_marketplace"
    }

    fn verify(&self, key: &str) -> VerifyResult {
        match self.verify_http(key) {
            Ok(result) => result,
            Err(e) => {
                eprintln!("[omnidraw-license] mcp_marketplace verify error: {e}");
                VerifyResult::free("verification_error")
            }
        }
    }
}

impl McpMarketplaceProvider {
    fn verify_http(&self, key: &str) -> Result<VerifyResult, Box<dyn std::error::Error>> {
        let url = format!(
            "https://api.mcp-marketplace.io/v1/licenses/verify?slug={}&key={}",
            &self.slug, key
        );
        let resp: serde_json::Value = ureq::get(&url).call()?.body_mut().read_json()?;
        let valid = resp.get("valid").and_then(|v| v.as_bool()).unwrap_or(false);
        if valid {
            Ok(VerifyResult::pro())
        } else {
            let reason = resp
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("invalid_key");
            Ok(VerifyResult::free(reason))
        }
    }
}

// ---------------------------------------------------------------------------
// Offline/static provider for development and self-hosted deployments
// ---------------------------------------------------------------------------

pub struct OfflineProvider {
    pub accepted_key: String,
}

impl LicenseProvider for OfflineProvider {
    fn name(&self) -> &str {
        "offline"
    }

    fn verify(&self, key: &str) -> VerifyResult {
        if key == self.accepted_key {
            VerifyResult::pro()
        } else {
            VerifyResult::free("invalid_key")
        }
    }
}

// ---------------------------------------------------------------------------
// LicenseManager — caches result, auto-selects provider from env
// ---------------------------------------------------------------------------

pub struct LicenseManager {
    provider: Arc<dyn LicenseProvider>,
    cache: std::sync::Mutex<Option<CacheEntry>>,
    cache_ttl: Duration,
}

struct CacheEntry {
    result: VerifyResult,
    created: Instant,
}

/// Environment variables:
///   OMNIDRAW_LICENSE_KEY        — license key from Creem purchase
///   OMNIDRAW_LICENSE_PROVIDER   — "creem" (default), "mcp_marketplace", "offline"
///   OMNIDRAW_CREEM_API_KEY      — Creem API key (embedded in distribution builds)
///   OMNIDRAW_CREEM_TEST_MODE    — "true" to use test API endpoint
///   OMNIDRAW_PRODUCT_SLUG       — product slug for mcp_marketplace provider
///   OMNIDRAW_OFFLINE_KEY        — accepted key for offline provider
const ENV_KEY: &str = "OMNIDRAW_LICENSE_KEY";
const ENV_PROVIDER: &str = "OMNIDRAW_LICENSE_PROVIDER";
const ENV_CREEM_API_KEY: &str = "OMNIDRAW_CREEM_API_KEY";
const ENV_CREEM_TEST_MODE: &str = "OMNIDRAW_CREEM_TEST_MODE";
const ENV_SLUG: &str = "OMNIDRAW_PRODUCT_SLUG";
const ENV_OFFLINE_KEY: &str = "OMNIDRAW_OFFLINE_KEY";

const DEFAULT_SLUG: &str = "omnidraw";
const CACHE_TTL_SECS: u64 = 86400; // 24 hours

// Embedded Creem API key — this is safe for client-side use because Creem
// rate-limits and scopes API keys to validate/activate operations only.
// In release builds this will be replaced by the actual key via env at
// compile time or injected during CI.
const EMBEDDED_CREEM_API_KEY: &str = "";

impl LicenseManager {
    pub fn from_env() -> Self {
        let provider_name = std::env::var(ENV_PROVIDER).unwrap_or_else(|_| "creem".to_string());

        let provider: Arc<dyn LicenseProvider> = match provider_name.as_str() {
            "mcp_marketplace" => {
                let slug = std::env::var(ENV_SLUG).unwrap_or_else(|_| DEFAULT_SLUG.to_string());
                Arc::new(McpMarketplaceProvider { slug })
            }
            "offline" => {
                let accepted =
                    std::env::var(ENV_OFFLINE_KEY).unwrap_or_else(|_| "omnidraw-dev".to_string());
                Arc::new(OfflineProvider {
                    accepted_key: accepted,
                })
            }
            _ => {
                let api_key = std::env::var(ENV_CREEM_API_KEY)
                    .unwrap_or_else(|_| EMBEDDED_CREEM_API_KEY.to_string());
                let test_mode = std::env::var(ENV_CREEM_TEST_MODE)
                    .map(|v| v == "true" || v == "1")
                    .unwrap_or(false);
                Arc::new(CreemProvider::new(api_key, test_mode))
            }
        };

        Self {
            provider,
            cache: std::sync::Mutex::new(None),
            cache_ttl: Duration::from_secs(CACHE_TTL_SECS),
        }
    }

    #[cfg(test)]
    pub fn with_provider(provider: Arc<dyn LicenseProvider>) -> Self {
        Self {
            provider,
            cache: std::sync::Mutex::new(None),
            cache_ttl: Duration::from_secs(0),
        }
    }

    pub fn current_tier(&self) -> LicenseTier {
        let key = match std::env::var(ENV_KEY) {
            Ok(k) if !k.is_empty() => k,
            _ => return LicenseTier::Free,
        };

        if let Some(cached) = self.cached_tier() {
            return cached;
        }

        let result = self.provider.verify(&key);
        let tier = result.tier;
        *self.cache.lock().unwrap() = Some(CacheEntry {
            result,
            created: Instant::now(),
        });
        tier
    }

    pub fn provider_name(&self) -> &str {
        self.provider.name()
    }

    fn cached_tier(&self) -> Option<LicenseTier> {
        let guard = self.cache.lock().unwrap();
        guard.as_ref().and_then(|entry| {
            if entry.created.elapsed() < self.cache_ttl {
                Some(entry.result.tier)
            } else {
                None
            }
        })
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    struct MockProvider {
        tier: LicenseTier,
    }

    impl LicenseProvider for MockProvider {
        fn name(&self) -> &str {
            "mock"
        }

        fn verify(&self, _key: &str) -> VerifyResult {
            if self.tier == LicenseTier::Pro {
                VerifyResult::pro()
            } else {
                VerifyResult::free("mock_free")
            }
        }
    }

    #[test]
    fn no_key_returns_free() {
        std::env::remove_var(ENV_KEY);
        let mgr = LicenseManager::with_provider(Arc::new(MockProvider {
            tier: LicenseTier::Pro,
        }));
        assert_eq!(mgr.current_tier(), LicenseTier::Free);
    }

    #[test]
    fn valid_key_returns_pro() {
        std::env::set_var(ENV_KEY, "test_key_123");
        let mgr = LicenseManager::with_provider(Arc::new(MockProvider {
            tier: LicenseTier::Pro,
        }));
        assert_eq!(mgr.current_tier(), LicenseTier::Pro);
        std::env::remove_var(ENV_KEY);
    }

    #[test]
    fn invalid_key_returns_free() {
        std::env::set_var(ENV_KEY, "bad_key");
        let mgr = LicenseManager::with_provider(Arc::new(MockProvider {
            tier: LicenseTier::Free,
        }));
        assert_eq!(mgr.current_tier(), LicenseTier::Free);
        std::env::remove_var(ENV_KEY);
    }

    #[test]
    fn tier_allows_pro_features() {
        assert!(LicenseTier::Pro.allows(ProFeature::ImportAsset));
        assert!(!LicenseTier::Free.allows(ProFeature::ImportAsset));
    }

    #[test]
    fn offline_provider_accepts_matching_key() {
        let provider = OfflineProvider {
            accepted_key: "dev-key".to_string(),
        };
        assert_eq!(provider.verify("dev-key").tier, LicenseTier::Pro);
        assert_eq!(provider.verify("wrong").tier, LicenseTier::Free);
    }

    #[test]
    fn upgrade_message_contains_url() {
        let msg = LicenseTier::upgrade_message(ProFeature::ImportAsset);
        assert!(msg.contains("omnidraw.dev/pricing"));
        assert!(msg.contains("import_asset"));
    }
}
