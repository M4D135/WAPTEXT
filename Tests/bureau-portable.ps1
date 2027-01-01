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
        try { $element = & $read }
        catch [System.Windows.Automation.ElementNotAvailableException] { $element = $null }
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
# Le fichier peut etre momentanement verrouille pendant le remplacement.
# Seules les boucles d'attente utilisent cette lecture. Le controle final
# reste strict et relit le contenu une fois l'ecriture terminee.
function Read-WaptextProfile {
    try { [IO.File]::ReadAllText($config) | ConvertFrom-Json }
    catch [System.IO.IOException] { return $null }
    catch [System.UnauthorizedAccessException] { return $null }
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
        # L'initialisation du panneau rend temporairement le menu inactif.
        # Attendre le formulaire issu du moteur avant toute interaction.
        $null = Find-WaptextButton 'Enregistrer dans ce dossier portable'
        $null = [WxTest]::SetForegroundWindow($handle)
        Start-Sleep -Milliseconds 1200
        $condition = [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty, $name)
        $saved = $false
        for ($attempt=0; $attempt -lt 6; $attempt++) {
            try {
                if (!$window.FindFirst($scope, $condition)) {
                    $toggle = Find-WaptextButton 'Th?me de l?interface*'
                    Write-Output "Menu pret pour $mode"
                    Use-WaptextControl $toggle
                }
                $choice = Wait-WaptextControl 'choix du theme' { $window.FindFirst($scope, $condition) }
                Write-Output "Choix $mode : $($choice.Current.ControlType.ProgrammaticName)"
                $clicked = $false
                if ($attempt % 2 -eq 0) {
                    $rect = $choice.Current.BoundingRectangle
                    if (!$rect.IsEmpty) {
                        $clicked = [WxTest]::ClickWebChoice($handle, [int]($rect.X+$rect.Width/2), [int]($rect.Y+$rect.Height/2))
                    }
                }
                if ($clicked) { Write-Output 'Clic sur le choix dans la WebView de test' }
                else { Use-WaptextControl $choice }
            } catch [System.Windows.Automation.ElementNotAvailableException] {
                Write-Output 'Menu referme pendant le clic, verification du fichier'
            }
            # Le choix peut disparaitre avant le retour d'Invoke. Ne pas
            # rejouer un clic ayant deja modifie le fichier.
            for ($n=0; $n -lt 12; $n++) {
                Start-Sleep -Milliseconds 200
                if (Test-Path $config) {
                    $storedTheme = (Read-WaptextProfile).appearance.display.theme
                    if ($storedTheme -ceq $mode) { $saved = $true; break }
                }
            }
            if ($saved) { break }
        }
        if (!$saved) { throw "Echec de la sauvegarde du theme $mode" }
        Write-Output "Theme $mode enregistre sans export"
    } finally {
        if (!$app.HasExited) {
            $null = $app.CloseMainWindow()
            if (!$app.WaitForExit(5000)) { $app.Kill() }
        }
    }
}

# L'outil Config s'execute depuis le meme ZIP, sur des donnees fictives.
$tool = Join-Path $root 'Config\WAPTEXT-Config.exe'
$source = Join-Path $root 'Config\Exemples\cartographie.csv'
if (!(Test-Path $tool) -or !(Test-Path $source)) { throw 'Config ou exemple absent du ZIP.' }
$copies = Join-Path $root 'Mes exports'
New-Item $copies -ItemType Directory | Out-Null

# Les boites Ouvrir et Enregistrer sous sont natives. Limiter les controles
# au dialogue de l'application ou de son propre processus WebView2.
Add-Type -TypeDefinition @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class WxTest {
 public delegate bool Iter(IntPtr h,IntPtr l);
 [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p,Iter f,IntPtr d);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder c,int n);
 [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr h);
 [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr h);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h,int id,IntPtr n,string value);
 [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,int id,IntPtr n,IntPtr arg);
 public static string C(IntPtr h){StringBuilder c=new StringBuilder(128);GetClassName(h,c,128);return c.ToString();}
 [DllImport("user32.dll")] static extern bool EnumWindows(Iter f,IntPtr d);
 [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h,int flag);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [StructLayout(LayoutKind.Sequential)] struct Point {public int x,y;}
 [StructLayout(LayoutKind.Sequential)] struct Rect {public int left,top,right,bottom;}
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] static extern bool ScreenToClient(IntPtr h,ref Point p);
 // Limiter le clic a un enfant WebView2 visible du processus teste.
 public static bool ClickWebChoice(IntPtr owner,int x,int y){
  IntPtr target=IntPtr.Zero;
  EnumChildWindows(owner,delegate(IntPtr h,IntPtr l){
   string c=C(h);
   if(!IsWindowVisible(h)||(!c.StartsWith("Chrome_WidgetWin_")&&c!="Chrome_RenderWidgetHostHWND"))return true;
   Rect r;
   if(!GetWindowRect(h,out r)||x<r.left||x>=r.right||y<r.top||y>=r.bottom)return true;
   target=h;
   return c!="Chrome_RenderWidgetHostHWND";
  },IntPtr.Zero);
  Point p=new Point{x=x,y=y};
  if(target==IntPtr.Zero||!ScreenToClient(target,ref p))return false;
  IntPtr pos=(IntPtr)((p.y<<16)|(p.x&65535));
  return PostMessage(target,512,IntPtr.Zero,pos)&&PostMessage(target,513,(IntPtr)1,pos)&&PostMessage(target,514,IntPtr.Zero,pos);
 }
 public static int ProcessOf(IntPtr window){
  uint pid;
  GetWindowThreadProcessId(window,out pid);
  return (int)pid;
 }
 public static IntPtr Dialog(IntPtr owner,int[] children){
  IntPtr found=IntPtr.Zero;
  EnumWindows(delegate(IntPtr h,IntPtr l){
   if(!IsWindowVisible(h)||C(h)!="#32770")return true;
   if(Array.IndexOf(children,ProcessOf(h))<0 && (children.Length==1 || GetAncestor(h,3)!=owner))return true;
   found=h;
   return false;
  },IntPtr.Zero);
  return found;
 }
 [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")] static extern IntPtr ReadText(IntPtr h,int id,IntPtr size,StringBuilder value);
 [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")] static extern IntPtr SelectAll(IntPtr h,int id,IntPtr start,IntPtr end);
 public static string Write(int proc,IntPtr dialog,string file){
  uint pid;
  GetWindowThreadProcessId(dialog,out pid);
  if(pid!=proc||C(dialog)!="#32770")return "cible";
  IntPtr ed=IntPtr.Zero,ok=IntPtr.Zero;
  EnumChildWindows(dialog,delegate(IntPtr h,IntPtr l){
    uint p;
    GetWindowThreadProcessId(h,out p);
    if(p!=pid||!IsWindowVisible(h))return true;
    int id=GetDlgCtrlID(h);
    IntPtr a=GetParent(h),b=GetParent(a);
    string cl=C(h);
    if(cl=="Edit"){
      StringBuilder value=new StringBuilder(128);
      ReadText(h,13,(IntPtr)value.Capacity,value);
      string name=System.IO.Path.GetFileName(file);
      if(value.ToString()==name||value.ToString()==System.IO.Path.GetFileNameWithoutExtension(name))ed=h;
      if(id==1152||id==1148||GetDlgCtrlID(a)==1148||GetDlgCtrlID(b)==1148||C(a)=="ComboBox"&&C(b)=="ComboBoxEx32")ed=h;
    }
    if(cl=="Button"&&id==1)ok=h;
    return true;
  },IntPtr.Zero);
  if(ed==IntPtr.Zero||ok==IntPtr.Zero)return "controle absent";
  // EM_REPLACESEL declenche les notifications d'edition du controle
  // compose de FileSaveDialog, dont le nom est deja preregle.
  SelectAll(ed,177,IntPtr.Zero,new IntPtr(-1));
  SendMessage(ed,194,(IntPtr)1,file);
  System.Threading.Thread.Sleep(450);
  StringBuilder current=new StringBuilder(1024);
  ReadText(ed,13,(IntPtr)current.Capacity,current);
  if(current.ToString()!=file)return "champ refuse";
  return PostMessage(ok,245,IntPtr.Zero,IntPtr.Zero)?"validation":"clic refuse";
 }
}
"@

function Find-WaptextButton([string]$name) {
    $button = [System.Windows.Automation.PropertyCondition]::new(
        $ui::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
    Wait-WaptextControl $name {
        $window.FindAll($scope, $button) |
            Where-Object { $_.Current.Name -like $name -and $_.Current.IsEnabled } |
            Select-Object -First 1
    }
}
# La demonstration peut proposer une verification avant le dialogue natif
# ou la projection. L'accord porte sur la fenetre de demonstration seule.
function Confirm-WaptextSlideCheck([string]$action) {
    $label = 'Continuer malgr' + [char]233 + ' tout'
    $condition = [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty, $label)
    $choice = $window.FindAll($scope, $condition) |
        Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::CheckBox -and $_.Current.IsEnabled } |
        Select-Object -First 1
    if (!$choice) { return $false }
    $toggle = $choice.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
    if ($toggle.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::Off) {
        throw 'Accord deja coche dans le controle des diapositives.'
    }
    $toggle.Toggle()
    $null = Use-WaptextControl (Find-WaptextButton ($action + ' malgr? tout'))
    return $true
}
function Set-WaptextFile([string]$buttonName, [string]$file, [switch]$SlideCheck) {
    $button = Find-WaptextButton $buttonName
    Write-Output "Action $buttonName"
    $children = @($app.Id)
    if ($buttonName -eq 'Fichiers') { $children += @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($app.Id) AND Name='msedgewebview2.exe'" |
        ForEach-Object { $_.ProcessId }) }
    Start-Sleep -Milliseconds 500
    Use-WaptextControl $button
    $dialog = [IntPtr]::Zero
    $checked = $false
    for ($i=0; $i -lt 100; $i++) {
        $dialog = [WxTest]::Dialog($handle, [int[]]$children)
        if ($dialog -ne [IntPtr]::Zero) { break }
        if ($SlideCheck -and !$checked) {
            $checked = Confirm-WaptextSlideCheck 'Exporter'
        }
        if ($i -eq 25 -and $buttonName -eq 'Fichiers') {
            # Certains moteurs exigent une activation clavier pour input file.
            Add-Type -AssemblyName System.Windows.Forms
            $null = [WxTest]::SetForegroundWindow($handle)
            $button.SetFocus()
            Start-Sleep -Milliseconds 300
            if ($button.Current.HasKeyboardFocus) {
                Write-Output 'Activation du bouton Fichiers au clavier'
                [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
            }
        }
        Start-Sleep -Milliseconds 200
    }
    if ($dialog -eq [IntPtr]::Zero) { throw "Dialogue de fichier absent pour $buttonName" }
    Write-Output 'Dialogue de fichier ouvert'
    Start-Sleep -Milliseconds 700
    $result = Wait-WaptextControl 'champ et validation du dialogue' {
        $active = [WxTest]::Dialog($handle, [int[]]$children)
        if ($active -ne [IntPtr]::Zero) {
            $status = [WxTest]::Write([WxTest]::ProcessOf($active), $active, $file)
            if ($status -ne 'controle absent') { $status }
        }
    }
    if ($result -ne 'validation') { throw "Dialogue de fichier : $result" }
    Start-Sleep -Milliseconds 750
}
function Test-WaptextReceipt([string]$file) {
    $null = Find-WaptextButton 'Ouvrir le dossier'
    $field = [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty, 'Fichier relu et v' + [char]233 + 'rifi' + [char]233)
    $actual = Wait-WaptextControl 'chemin du recu' {
        foreach ($receipt in $window.FindAll($scope, $field)) {
            if ($receipt.Current.ControlType -notin @([System.Windows.Automation.ControlType]::Edit,[System.Windows.Automation.ControlType]::Document)) { continue }
            $pattern = $null
            if ($receipt.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) {
                if ($pattern.Current.Value) { return $pattern.Current.Value }
            }
            if ($receipt.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern, [ref]$pattern)) {
                return $pattern.DocumentRange.GetText(-1).TrimEnd([char]13, [char]10)
            }
        }
    }
    if ($actual -ne $file) {
        Write-Output "Nom attendu : $([IO.Path]::GetFileName($actual) -eq [IO.Path]::GetFileName($file))"
        Write-Output "Dossier attendu : $([IO.Path]::GetDirectoryName($actual) -eq [IO.Path]::GetDirectoryName($file))"
        Write-Output "Fichier affiche existant : $(Test-Path -LiteralPath $actual -PathType Leaf)"
        throw 'Chemin du recu different du chemin choisi.'
    }
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw 'Fichier absent apres confirmation.' }
    Write-Output "Recu et chemin verifies : $([IO.Path]::GetFileName($file))"
}
# Dossier vierge. Le premier CSV ne fournit ni identifiants ni codes.
# Seul le lieu marque comme siege a un nom commencant par le code attendu.
$source = Join-Path $root 'communes.csv'
$towns = @'
Type;Id;VilleId;Nom;Alias;Latitude;Longitude
Ville;;;Village;;;
Site;;Village;Aalys;Campus|Siege;46.5;2.5
Site;;Village;Atelier Ouest;Rivage Bleu;46.7;2.1
'@
[IO.File]::WriteAllText($source, $towns)
$rules = Join-Path $root 'codes et services.json'
$fixture = @{
    OUBase = @(@{Nom='PREPROD'; OU='OU=Pilote,OU=Autre,DC=example,DC=invalid'})
    # La racine fictive recouvre la fiche pilote. Le domaine externe
    # doit laisser les deux applications en lecture locale.
    OUSite = @(@{Nom='Pilote'; OU='OU=Pilote,OU=Autre,DC=example,DC=invalid'})
    CONF = @(@{PreprodSite='007'; Domaine='externe.invalid'})
    # Seul l'alias du CSV correspond au motif. Le code ne se deduit
    # ni du debut ni de la fin du nom du site ou de son alias.
    TAGS = @(@{Site='PREPROD'; Tag='BB'}, @{Site='Rivage *'; Tag='QZ'})
    NameCatalogue = @(@{Site='BB'; Service='015'}, @{Site='QZ'; Service='024'})
}
[IO.File]::WriteAllText($rules, ($fixture | ConvertTo-Json -Depth 8))
function Test-WaptextSites([string]$path, [switch]$SitesOnly) {
    $text = [IO.File]::ReadAllText($path)
    if ($text -match 'OU=|DC=|V2DirectorySites|NameCatalogue|externe\.invalid|OUSite') { throw 'Donnees non portables dans la configuration.' }
    $doc = ConvertFrom-Json $text
    if ($SitesOnly) {
        if ($doc.format -cne 'WAPTEXT-Sites-1') { throw 'Fichier de sites incorrect.' }
    } else { $doc = $doc.sites }
    $sites = @($doc.places)
    $parent = @($sites | Where-Object { $_.code -ceq 'AA' })
    $stage = @($sites | Where-Object { $_.code -ceq 'BB' })
    if ($sites.Count -ne 3 -or $parent.Count -ne 1 -or $stage.Count -ne 1 -or
        $parent[0].linkedCodes.Count -ne 1 -or $parent[0].linkedCodes[0] -cne 'BB' -or
        $parent[0].lat -ne 46.5 -or $parent[0].town -cne 'Village' -or $stage[0].services[0] -cne '015' -or
        !$stage[0].preprod -or $stage[0].preprodService -cne $fixture.CONF[0].PreprodSite) {
        throw 'Sites, geographie, rattachement ou services incorrects.'
    }
    $ordinary = @($sites | Where-Object { $_.label -ceq 'Atelier Ouest' })
    if ($ordinary.Count -ne 1 -or $ordinary[0].code -cne 'QZ' -or
        $ordinary[0].aliases -cnotcontains 'Rivage Bleu' -or $ordinary[0].lat -ne 46.7 -or
        $ordinary[0].services.Count -ne 1 -or $ordinary[0].services[0] -cne $fixture.NameCatalogue[1].Service -or
        $text -match 'Rivage \*|"TAGS"\s*:') {
        throw 'Code, alias ou service du site ordinaire incorrect, ou motif source conserve.'
    }
}
function Test-WaptextCopies([string]$json, [string]$zip) {
    $control = Join-Path ([IO.Path]::GetDirectoryName($zip)) 'Copie'
    Expand-Archive -LiteralPath $zip -DestinationPath $control
    $part = Join-Path $control 'WAPTEXT-Master.json'
    if ((Get-FileHash $json).Hash -ne (Get-FileHash $part).Hash) { throw 'JSON et ZIP differents.' }
    Test-WaptextSites $json
    Test-WaptextSites (Join-Path $control 'WAPTEXT-Sites.json') -SitesOnly
}
function Test-WaptextConfig([string]$folder) {
    $exports = Join-Path $copies $folder
    New-Item $exports -ItemType Directory | Out-Null
    $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root 'WebViewConfig'
    $app = Start-Process $tool -PassThru
    try {
        $handle = Wait-WaptextControl 'fenetre Config' {
            $app.Refresh()
            if ($app.MainWindowHandle -ne 0) { $app.MainWindowHandle }
        }
        $window = $ui::FromHandle($handle)
        if ($window.Current.ProcessId -ne $app.Id) { throw 'Fenetre inattendue.' }
        Set-WaptextFile 'Fichiers' $source
        Set-WaptextFile 'Fichiers' $rules
        Use-WaptextControl (Find-WaptextButton 'Analyser la s*lection')
        $zip = Join-Path $exports 'WAPTEXT-configuration.zip'
        $json = Join-Path $exports 'WAPTEXT-Master.json'
        Set-WaptextFile 'Exporter le ZIP' $zip
        Test-WaptextReceipt $zip
        Set-WaptextFile 'Cr*er WAPTEXT-Master.json' $json
        Test-WaptextReceipt $json
        if (@(Get-ChildItem $exports -File).Count -ne 2) { throw 'Nombre de fichiers inattendu.' }
        Test-WaptextCopies $json $zip
        Write-Output 'Exports Config verifies, rattachement automatique et contenu identique dans le ZIP et le JSON'
    } finally {
        if (!$app.HasExited) {
            $null = $app.CloseMainWindow()
            if (!$app.WaitForExit(5000)) { $app.Kill() }
        }
    }
}
function Test-WaptextConsoleCopies {
    # Pendant le reimport, le dossier contient toujours le service precedent.
    # Les deux copies doivent deja contenir la mise a jour et le lien conserve.
    $before = (Get-FileHash $config).Hash
    $jsonFolder = New-Item (Join-Path $copies 'Console JSON') -ItemType Directory
    $zipFolder = New-Item (Join-Path $copies 'Console ZIP') -ItemType Directory
    $json = Join-Path $jsonFolder.FullName 'WAPTEXT-Master.json'
    $zip = Join-Path $zipFolder.FullName 'WAPTEXT-Configuration.zip'
    # Le contenu s'affiche avant toute ecriture.
    Use-WaptextControl (Find-WaptextButton 'Exporter une copie ailleurs*')
    Set-WaptextFile 'Cr?er le fichier*' $json
    $null = Find-WaptextButton 'Ouvrir le dossier'
    Test-WaptextSites $json
    if ((Get-FileHash $config).Hash -ne $before) { throw 'Profil modifie par la copie JSON.' }

    $title = 'Autres r' + [char]233 + 'glages et export ZIP'
    $summary = Wait-WaptextControl 'options du ZIP' {
        $window.FindFirst($scope, [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty, $title))
    }
    Use-WaptextControl $summary
    Use-WaptextControl (Find-WaptextButton 'Pr?parer un ZIP avec fichiers s?par?s')
    Set-WaptextFile 'Cr?er le ZIP*' $zip
    $null = Find-WaptextButton 'Ouvrir le dossier'
    Test-WaptextCopies $json $zip
    if ((Get-FileHash $config).Hash -ne $before) { throw 'Profil modifie par la copie ZIP.' }
    Write-Output 'Console avant enregistrement direct, lien et nouveau service verifies dans le JSON, le ZIP et les sites, profil intact'
}

Test-WaptextConfig 'Config initial'
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root 'WebView'
Test-WaptextTheme 'Sombre' 'dark'
function Import-WaptextSites([switch]$CheckCopies) {
    # Le premier Importer charge les lieux. Une fois le CSV choisi, seul
    # le bouton de la configuration de codes porte encore le nom Importer.
    $app = Start-Process $exe -ArgumentList '--outil Pack' -PassThru
    try {
        $handle = Wait-WaptextControl 'fenetre de la console' {
            $app.Refresh()
            if ($app.MainWindowHandle -ne 0) { $app.MainWindowHandle }
        }
        $window = $ui::FromHandle($handle)
        if ($window.Current.ProcessId -ne $app.Id) { throw 'Fenetre inattendue.' }
        $null = Find-WaptextButton 'Enregistrer dans ce dossier portable'
        Set-WaptextFile 'Importer*' $source
        $null = Find-WaptextButton 'Changer le fichier*'
        Set-WaptextFile 'Importer*' $rules
        $null = Wait-WaptextControl 'apercu du rattachement' {
            $window.FindFirst($scope, [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty, 'BB'))
        }
        if ($CheckCopies) { Test-WaptextConsoleCopies }
        Use-WaptextControl (Find-WaptextButton 'Enregistrer dans ce dossier portable')
        $null = Wait-WaptextControl 'enregistrement des sites' {
            $stored = Read-WaptextProfile
            # Le nombre de fiches ne change pas au deuxieme import.
            $stored.sites.places.Count -eq 3 -and @($stored.sites.places | Where-Object {
                $_.code -ceq 'BB' -and $_.preprodService -ceq $fixture.CONF[0].PreprodSite
            }).Count -eq 1
        }
        Test-WaptextSites $config
        if (([IO.File]::ReadAllText($config) | ConvertFrom-Json).appearance.display.theme -cne 'dark') { throw 'Autre reglage perdu.' }
    } finally {
        if (!$app.HasExited) {
            $null = $app.CloseMainWindow()
            if (!$app.WaitForExit(5000)) { $app.Kill() }
        }
    }
}

Import-WaptextSites
Write-Output 'Import direct et sauvegarde des trois fiches, services et rattachement automatique OK'
Write-Output 'Siege unique du CSV sans identifiants, aucun parent dans la configuration OK'
# Au deuxieme import, le service change et la source ne donne plus le parent.
# Le dossier portable doit retrouver le lien sans nouvelle saisie.
[IO.File]::WriteAllText($source, $towns.Replace('|Siege',''))
$fixture.CONF[0].PreprodSite = '008'
$fixture.NameCatalogue[1].Service = '026'
[IO.File]::WriteAllText($rules, ($fixture | ConvertTo-Json -Depth 8))
$before = (Get-FileHash $config).Hash
Test-WaptextConfig 'Config reimport'
if ((Get-FileHash $config).Hash -ne $before) { throw 'Profil modifie par Config.' }
Write-Output 'Config sans parent, lien du dossier et nouveau service verifies, profil intact'
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root 'WebView'
Import-WaptextSites -CheckCopies
Write-Output 'Reimport sans parent, service actualise et rattachement conserve OK'
Test-WaptextTheme 'Clair' 'light'
Test-WaptextSites $config
$result = (& (Join-Path $root 'waptext-cli.exe') --json --config | ConvertFrom-Json)
if ($LASTEXITCODE -or !$result.ok -or !$result.data.portable -or $result.data.sites -ne 3 -or $result.data.preprod -ne 1) {
    throw 'Echec de la relecture CLI.'
}
Write-Output 'Reouverture, rattachement et relecture CLI OK'

# La supervision de demonstration reste isolee du compte et du fichier portable.
$original = (Get-FileHash $config).Hash
$app = Start-Process $exe -ArgumentList '--outil Supervision' -PassThru
try {
    $handle = Wait-WaptextControl 'fenetre Supervision' {
        $app.Refresh()
        if ($app.MainWindowHandle -ne 0) { $app.MainWindowHandle }
    }
    $window = $ui::FromHandle($handle)
    if ($window.Current.ProcessId -ne $app.Id) { throw 'Fenetre inattendue.' }
    Use-WaptextControl (Find-WaptextButton 'Essayer la d?monstration')
    Use-WaptextControl (Find-WaptextButton 'Pr?senter')
    $null = Find-WaptextButton 'Composer automatiquement'
    $pageFile = Join-Path $copies 'WAPTEXT-Supervision.html'
    Set-WaptextFile 'Exporter' $pageFile -SlideCheck
    $null = Wait-WaptextControl 'export des diapositives' {
        if (Test-Path -LiteralPath $pageFile -PathType Leaf) {
            $body = [IO.File]::ReadAllText($pageFile)
            $body.Contains('</html>') -and $body.Contains('donn') -and $body.Contains('<figure id="p2">') -and $body.Contains('Postes du parc')
        }
    }
    if ([IO.File]::ReadAllText($pageFile) -match 'POSTE-|P990001|demo-\d{4}|192\.0\.2\.|00000000-0000-4000-8000-|example\.invalid|<script') { throw 'Contenu inattendu.' }
    Use-WaptextControl (Find-WaptextButton 'Pr?senter')
    # Le panneau de controle a lui aussi un bouton Revenir. Attendre
    # Suivant pour distinguer la projection et ne jamais renvoyer l'accord.
    $next = [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty, 'Suivant')
    $null = Wait-WaptextControl 'projection ou controle des diapositives' {
        if (Confirm-WaptextSlideCheck 'Pr?senter') { return $true }
        $window.FindFirst($scope, $next)
    }
    Use-WaptextControl (Find-WaptextButton 'Suivant')
    $null = Find-WaptextButton 'Pr?c?dent'
    Use-WaptextControl (Find-WaptextButton 'Revenir ? la pr?paration')
    $null = Find-WaptextButton 'Composer automatiquement'
    if ((Get-FileHash $config).Hash -ne $original) { throw 'Configuration modifiee en demonstration.' }
    Write-Output 'Supervision demo, composition, HTML, projection et profil intact OK'
} finally {
    if (!$app.HasExited) {
        $null = $app.CloseMainWindow()
        if (!$app.WaitForExit(5000)) { $app.Kill() }
    }
}
