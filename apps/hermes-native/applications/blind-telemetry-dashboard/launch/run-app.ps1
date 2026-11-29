# Auto-generated native launcher for Operations Telemetry & KPI Dashboard (blind-telemetry-dashboard)
param([string]$Screenshot = "")
if ($Screenshot -ne "") {
    cargo run --locked -p doofusdock-demo -- --app "applications/blind-telemetry-dashboard" --app-screenshot $Screenshot
} else {
    cargo run --locked -p doofusdock-demo -- --app "applications/blind-telemetry-dashboard"
}
