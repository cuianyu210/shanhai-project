param(
    [string]$GodotEngine = 'D:\UECodes\godot\Godot_v4.7.2-stable_mono_win64\Godot_v4.7.2-stable_mono_win64_console.exe',
    [switch]$Render
)
$ErrorActionPreference = 'Stop'
$priorSeed=$env:SHANHAI_SEED
$priorLegacy=$env:SHANHAI_LEGACY_VALIDATION
$env:SHANHAI_SEED='42'
$projectRoot = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $projectRoot
if (-not (Test-Path -LiteralPath $GodotEngine)) { throw "User-selected Godot executable not found: $GodotEngine" }
$logDir = Join-Path $projectRoot 'output/demo'
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
[System.IO.File]::WriteAllText((Join-Path $projectRoot 'output/.gdignore'), '')
function Invoke-Check([string]$Program, [string[]]$Arguments, [string]$Log, [string]$Marker = '') {
    $result = & $Program @Arguments 2>&1
    $code = $LASTEXITCODE
    $result | Set-Content -LiteralPath (Join-Path $logDir $Log) -Encoding utf8
    $body = $result -join [Environment]::NewLine
    if ($code -ne 0 -or $body -match '(?m)^(SCRIPT ERROR|ERROR:)' -or ($Marker -ne '' -and -not $body.Contains($Marker))) {
        throw "Check failed: $Program $($Arguments -join ' ') -- see $Log $body"
    }
    Write-Output "PASS $Log"
}
Invoke-Check $GodotEngine @('--version') 'engine-version.log' '4.7.2'
Invoke-Check 'cargo' @('fmt','--manifest-path','rust/Cargo.toml','--','--check') 'format.log'
Invoke-Check 'cargo' @('test','--offline','--locked','--manifest-path','rust/Cargo.toml') 'rust-tests.log' 'test result: ok'
Invoke-Check 'cargo' @('test','--offline','--locked','--manifest-path','rust/Cargo.toml','--example','duel_balance') 'duel-policy-tests.log' 'test result: ok'
Invoke-Check 'cargo' @('clippy','--offline','--locked','--manifest-path','rust/Cargo.toml','--all-targets','--all-features','--','-D','warnings') 'clippy.log'
Invoke-Check 'cargo' @('build','--offline','--locked','--manifest-path','rust/Cargo.toml','--features','test-harness') 'harness-build.log'
Invoke-Check $GodotEngine @('--headless','--editor','--path','.','--import','--fixed-fps','1000000') 'import.log'
$env:SHANHAI_LEGACY_VALIDATION='1'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/icon_config.gd','--quit-after','120') 'icon-config.log' 'ICON_CONFIG_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/opening_smoke.gd','--quit-after','300') 'opening-smoke.log' 'OPENING_SMOKE_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/card_deal.gd','--quit-after','300') 'card-deal.log' 'CARD_DEAL_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/evolution_smoke.gd','--quit-after','600') 'evolution-smoke.log' 'EVOLUTION_SMOKE_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/move_list.gd','--quit-after','600') 'move-list.log' 'MOVE_LIST_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/pile_grid.gd','--quit-after','600') 'pile-grid.log' 'PILE_GRID_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/energy_choice.gd','--quit-after','600') 'energy-choice.log' 'ENERGY_CHOICE_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/ui_spacing.gd','--quit-after','600') 'ui-spacing.log' 'UI_SPACING_PASS'
Invoke-Check 'cargo' @('run','--offline','--locked','--manifest-path','rust/Cargo.toml','--example','evolution_balance','--','1000') 'evolution-balance.log' 'policy=decisions'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/tutorial_layout.gd','--quit-after','300') 'tutorial-layout.log' 'TUTORIAL_LAYOUT_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/hud_cleanup.gd','--quit-after','300') 'hud-cleanup.log' 'HUD_CLEANUP_PASS'
foreach ($scenario in @('startup','win','lose')) {
    $env:SHANHAI_SMOKE=$scenario
    Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/scene_smoke.gd','--quit-after','300') "smoke-$scenario.log" "DEMO_SMOKE_PASS mode=$scenario"
}
Remove-Item Env:\SHANHAI_SMOKE -ErrorAction SilentlyContinue
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/diagnostic_smoke.gd','--quit-after','300') 'diagnostic-probe.log' 'DIAGNOSTIC_SCENE_PASS'
$diagnosticMarker = Get-Content -LiteralPath (Join-Path $logDir 'diagnostic-probe.log') | Where-Object { $_.StartsWith('SHANHAI_LOG_DIR ') } | Select-Object -Last 1
if (-not $diagnosticMarker) { throw 'Diagnostic probe did not report its session directory.' }
$diagnosticSession = $diagnosticMarker.Substring('SHANHAI_LOG_DIR '.Length)
Invoke-Check 'python' @('tools/verify_diagnostics.py','--session',$diagnosticSession) 'diagnostic-check.log' 'DIAGNOSTIC_LOG_CHECK_PASS'
if ($Render) {
    $env:SHANHAI_DEAL_CAPTURE='1'
    Invoke-Check $GodotEngine @('--path','.','--resolution','1280x720','--script','res://tests/card_deal.gd','--quit-after','600') 'card-deal-render.log' 'CARD_DEAL_PASS'
    Remove-Item Env:\SHANHAI_DEAL_CAPTURE -ErrorAction SilentlyContinue
    $env:SHANHAI_SPACING_CAPTURE='1'
    foreach ($size in @('1280x720','1280x800','1200x900','1680x720','2548x1320')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/ui_spacing.gd','--quit-after','600') "ui-spacing-$size.log" 'UI_SPACING_PASS'
    }
    Remove-Item Env:\SHANHAI_SPACING_CAPTURE -ErrorAction SilentlyContinue
    $env:SHANHAI_ENERGY_CHOICE_CAPTURE='1'
    foreach ($size in @('1280x720','1280x800','1200x900','1680x720','2548x1320')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/energy_choice.gd','--quit-after','600') "energy-choice-$size.log" 'ENERGY_CHOICE_PASS'
    }
    Remove-Item Env:\SHANHAI_ENERGY_CHOICE_CAPTURE -ErrorAction SilentlyContinue
    $env:SHANHAI_PILE_CAPTURE='1'
    foreach ($size in @('1280x720','1280x800','1200x900','1680x720','2548x1320')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/pile_grid.gd','--quit-after','600') "pile-grid-$size.log" 'PILE_GRID_PASS'
    }
    Remove-Item Env:\SHANHAI_PILE_CAPTURE -ErrorAction SilentlyContinue
    $env:SHANHAI_MOVE_CAPTURE='1'
    foreach ($size in @('1280x720','1200x900','1680x720','2548x1320')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/move_list.gd','--quit-after','600') "move-list-$size.log" 'MOVE_LIST_PASS'
    }
    Remove-Item Env:\SHANHAI_MOVE_CAPTURE -ErrorAction SilentlyContinue
    $env:SHANHAI_CARD_CAPTURE='verified'
    foreach ($size in @('1280x720','2548x1320')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/card_text_render.gd','--quit-after','600') "card-text-$size.log" 'CARD_TEXT_RENDER_PASS'
    }
    Remove-Item Env:SHANHAI_CARD_CAPTURE -ErrorAction SilentlyContinue
    $env:SHANHAI_EVOLUTION_CAPTURE='1'
    foreach ($size in @('1280x720','1280x800','1200x900','1680x720')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/evolution_smoke.gd','--quit-after','4000') "evolution-render-$size.log" 'EVOLUTION_SMOKE_PASS'
    }
    Remove-Item Env:SHANHAI_EVOLUTION_CAPTURE -ErrorAction SilentlyContinue
    $env:SHANHAI_TUTORIAL_CAPTURE='1'
    $env:SHANHAI_HUD_CAPTURE='1'
    foreach ($size in @('1280x720','1280x800','1200x900','1680x720','2548x1320')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/tutorial_layout.gd','--quit-after','300') "tutorial-layout-$size.log" 'TUTORIAL_LAYOUT_PASS'
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/hud_cleanup.gd','--quit-after','300') "hud-cleanup-$size.log" 'HUD_CLEANUP_PASS'
    }
    Remove-Item Env:\SHANHAI_TUTORIAL_CAPTURE -ErrorAction SilentlyContinue
    Remove-Item Env:\SHANHAI_HUD_CAPTURE -ErrorAction SilentlyContinue
    $env:SHANHAI_CAPTURE='full'
    Invoke-Check $GodotEngine @('--path','.','--resolution','1280x720','--script','res://tests/opening_render.gd','--quit-after','1200') 'render-16-9.log' 'OPENING_RENDER_PASS'
    $env:SHANHAI_CAPTURE='initial'
    foreach ($size in @('1280x800','1200x900','1680x720')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/opening_render.gd','--quit-after','300') "render-$size.log" 'OPENING_RENDER_PASS'
    }
    Remove-Item Env:\SHANHAI_CAPTURE -ErrorAction SilentlyContinue
}
Remove-Item Env:SHANHAI_LEGACY_VALIDATION -ErrorAction SilentlyContinue
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/art_resources.gd','--quit-after','300') 'art-resources.log' 'ART_RESOURCES_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/actor_animation.gd','--quit-after','300') 'actor-animation.log' 'ACTOR_ANIMATION_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/creature_playback.gd','--quit-after','3600') 'creature-playback.log' 'CREATURE_PLAYBACK_PASS'
# Reproduce both player sessions on the actual, integrity-checked opening model.
try {
    foreach ($seed in @('1797431655638495032','1797237769536500020')) {
        $env:SHANHAI_SEED=$seed
        Invoke-Check $GodotEngine @('--headless','--path','.','--fixed-fps','60','--script','res://tests/evolution_end_turn.gd','--quit-after','5000') "evolution-end-turn-$seed.log" 'EVOLUTION_END_TURN_PASS'
    }
} finally {
    $env:SHANHAI_SEED='42'
}
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/duel_audit.gd','--quit-after','600') 'duel-audit.log' 'DUEL_AUDIT_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/opening_duel.gd','--quit-after','1200') 'opening-duel.log' 'OPENING_DUEL_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--fixed-fps','60','--script','res://tests/tanggu_world.gd','--quit-after','4700') 'tanggu-world.log' 'TANGGU_WORLD_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--fixed-fps','60','--script','res://tests/tanggu_life.gd','--quit-after','4700') 'tanggu-life.log' 'TANGGU_LIFE_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--fixed-fps','60','--script','res://tests/tanggu_residents.gd','--quit-after','2300') 'tanggu-residents.log' 'TANGGU_RESIDENTS_PASS'
# Each phase boots a fresh process with its own test-only save namespace, never user saves.
$previousId=$env:SHANHAI_SAVE_TEST_ID
$previousPhase=$env:SHANHAI_SAVE_PHASE
try {
    $env:SHANHAI_SAVE_TEST_ID='case'+[guid]::NewGuid().ToString('N')
    foreach ($phase in @('first','Fishing','Tea','Herbs','Silk','Fruit','recover')) {
        $env:SHANHAI_SAVE_PHASE=$phase
        $logName="save-$phase.log"
        Invoke-Check $GodotEngine @('--headless','--path','.','--fixed-fps','60','--script','res://tests/tanggu_save.gd','--quit-after','1800') $logName "TANGGU_RESUME_PASS $phase"
        if (!(Select-String -LiteralPath (Join-Path $logDir $logName) -Pattern '^TANGGU_SAVE generation=')) { throw "No save committed: $phase" }
    }
} finally {
    $env:SHANHAI_SAVE_TEST_ID=$previousId
    $env:SHANHAI_SAVE_PHASE=$previousPhase
}
if ($Render) {
    $env:SHANHAI_WORLD_CAPTURE='1'
    foreach ($size in @('1280x720','1600x900','1920x1080','1280x800')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--fixed-fps','60','--script','res://tests/tanggu_world.gd','--quit-after','4700') "tanggu-$size.log" 'TANGGU_WORLD_PASS'
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--fixed-fps','60','--script','res://tests/tanggu_life.gd','--quit-after','4700') "tanggu-life-$size.log" 'TANGGU_LIFE_PASS'
    }
    Remove-Item Env:SHANHAI_WORLD_CAPTURE -ErrorAction SilentlyContinue
    $env:SHANHAI_DUEL_CAPTURE='1'
    foreach ($size in @('1280x720','1280x800','1200x900','1680x720','2548x1320')) {
        Invoke-Check $GodotEngine @('--path','.','--resolution',$size,'--script','res://tests/opening_duel.gd','--quit-after','1200') "opening-duel-$size.log" 'OPENING_DUEL_PASS'
    }
    Remove-Item Env:SHANHAI_DUEL_CAPTURE -ErrorAction SilentlyContinue
}
Invoke-Check 'cargo' @('build','--offline','--locked','--manifest-path','rust/Cargo.toml') 'production-build.log'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/brand_splash.gd','--max-fps','60','--quit-after','720') 'brand-splash.log' 'BRAND_SPLASH_PASS'
Invoke-Check $GodotEngine @('--headless','--path','.','--quit-after','480','--max-fps','60') 'production-smoke.log' 'SHANHAI_DEMO_READY'
Invoke-Check $GodotEngine @('--headless','--path','.','--script','res://tests/production_smoke.gd','--quit-after','300') 'production-contract.log' 'PRODUCTION_SMOKE_PASS'
$env:SHANHAI_SEED=$priorSeed
$env:SHANHAI_LEGACY_VALIDATION=$priorLegacy
Write-Output 'DEMO_VERIFY_PASS'
