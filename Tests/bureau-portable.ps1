# Recette isolee. Seule la fenetre du processus de test est pilotee.
param([Parameter(Mandatory=$true)][string]$Archive)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Recette reservee au profil ephemere du runner Windows.'
}
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root = Join-Path $env:RUNNER_TEMP ('wx-bureau-' + [guid]::NewGuid().ToString('N'))
New-Item $root -ItemType Directory | Out-Null
Expand-Archive -LiteralPath $Archive -DestinationPath $root
$exe = Join-Path $root 'WAPTEXT.exe'
$config = Join-Path $root 'WAPTEXT-Master.json'
$marker = Join-Path $root 'WAPTEXT.portable'
if ((Test-Path $config) -or [IO.File]::ReadAllText($marker) -cne ('WAPTEXT-Portable-1' + [char]10)) {
    throw 'Distribution portable inattendue.'
}
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--force-renderer-accessibility'
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root 'WebView'
$timer = [Diagnostics.Stopwatch]::StartNew()
$probe = Start-Process $exe -ArgumentList '--verifier --outil Pack' -PassThru
if (!$probe.WaitForExit(55000)) { $probe.Kill(); throw 'Expiration de la sonde WebView2' }
if ($probe.ExitCode -ne 0) { throw "Echec WebView2, code $($probe.ExitCode)" }
Write-Output "WebView2 Init OK en $($timer.ElapsedMilliseconds) ms"
if (Test-Path $config) { throw 'Ecriture sans modification du profil.' }

$ui = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]::Descendants
function Wait-WaptextControl([string]$step, [scriptblock]$read) {
    for ($i=0; $i -lt 100; $i++) {
        $element = & $read
        if ($element) { return $element }
        Start-Sleep -Milliseconds 200
    }
    throw "Controle absent : $step"
}
function Use-WaptextControl($element) {
    $supported = @($element.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName })
    Write-Output ("Actions UI : " + ($supported -join ' '))
    if ($supported -contains 'InvokePatternIdentifiers.Pattern') {
        $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    } elseif ($supported -contains 'ExpandCollapsePatternIdentifiers.Pattern') {
        $element.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
    } elseif ($supported -contains 'SelectionItemPatternIdentifiers.Pattern') {
        $element.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
    } elseif ($supported -contains 'TogglePatternIdentifiers.Pattern') {
        $element.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    } elseif ($element.Current.ControlType -eq [System.Windows.Automation.ControlType]::Text) {
        Use-WaptextControl ([System.Windows.Automation.TreeWalker]::ControlViewWalker.GetParent($element))
    } elseif ($element.Current.ControlType -in @([System.Windows.Automation.ControlType]::MenuItem,[System.Windows.Automation.ControlType]::Button)) {
        # WebView2 peut exposer menuitemradio sans InvokePattern.
        Add-Type -AssemblyName System.Windows.Forms
        $element.SetFocus()
        Start-Sleep -Milliseconds 180
        if (!$element.Current.HasKeyboardFocus) { throw 'Focus absent du choix de theme.' }
        [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
    } else { throw "Controle non activable : $($element.Current.ControlType.ProgrammaticName)" }
}
function Test-WaptextTheme([string]$name, [string]$mode) {
    $app = Start-Process $exe -ArgumentList '--outil Pack' -PassThru
    try {
        $handle = Wait-WaptextControl 'fenetre' {
            $app.Refresh()
            if ($app.MainWindowHandle -ne 0) { $app.MainWindowHandle }
        }
        $window = $ui::FromHandle($handle)
        if ($window.Current.ProcessId -ne $app.Id) { throw 'Fenetre inattendue.' }
        $buttons = [System.Windows.Automation.PropertyCondition]::new(
            $ui::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
        $toggle = Wait-WaptextControl 'bouton apparence' {
            $window.FindAll($scope, $buttons) |
                Where-Object { $_.Current.Name -like 'Th?me de l?interface*' -and $_.Current.IsEnabled } |
                Select-Object -First 1
        }
        Start-Sleep -Milliseconds 1200
        Write-Output "Menu pret pour $mode"
        Use-WaptextControl $toggle
        $choice = Wait-WaptextControl 'choix du theme' {
            $window.FindFirst($scope, [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty, $name))
        }
        Write-Output "Choix $mode : $($choice.Current.ControlType.ProgrammaticName)"
        Use-WaptextControl $choice
        $null = Wait-WaptextControl 'enregistrement automatique' {
            if (Test-Path $config) {
                try { ([IO.File]::ReadAllText($config) | ConvertFrom-Json).appearance.display.theme -ceq $mode }
                catch { $false }
            }
        }
        Write-Output "Theme $mode enregistre sans export"
    } finally {
        if (!$app.HasExited) {
            $null = $app.CloseMainWindow()
            if (!$app.WaitForExit(5000)) { $app.Kill() }
        }
    }
}

Test-WaptextTheme 'Sombre' 'dark'
# Ajouter une rubrique fictive, puis verifier sa conservation au redemarrage.
$master = [IO.File]::ReadAllText($config) | ConvertFrom-Json
$sites = @{format='WAPTEXT-Sites-1';places=@(@{label='Alpha';town='';aliases=@();code='AA';linkedCodes=@('BB')})}
$master | Add-Member -NotePropertyName sites -NotePropertyValue $sites
[IO.File]::WriteAllText($config, ($master | ConvertTo-Json -Depth 12))
Test-WaptextTheme 'Clair' 'light'
$stored = [IO.File]::ReadAllText($config) | ConvertFrom-Json
if ($stored.sites.places[0].linkedCodes[0] -cne 'BB') { throw 'Rattachement non conserve.' }
$result = (& (Join-Path $root 'waptext-cli.exe') --json --config | ConvertFrom-Json)
if ($LASTEXITCODE -or !$result.ok -or !$result.data.portable -or $result.data.sites -ne 1) {
    throw 'Echec de la relecture CLI.'
}
Write-Output 'Reouverture, rattachement et relecture CLI OK'
