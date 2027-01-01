# Banc Windows uniquement. Installation individuelle sur un profil libre.
# Aucun ajout de paquet WAPT et aucune connexion au serveur.
param([Parameter(Mandatory=$true)][string]$Setup, [Parameter(Mandatory=$true)][string]$Payload)
$ErrorActionPreference='Stop'
$setupPath=(Resolve-Path -LiteralPath $Setup).Path
$pack=(Resolve-Path -LiteralPath $Payload).Path
$dest=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\WAPTEXT'
$programs=[Environment]::GetFolderPath('Programs')
$shortcut=Join-Path $programs 'WAPTEXT.lnk'
$oldShortcut=Join-Path $programs 'WAPTEXT personnel.lnk'
$reg='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DEMO00-WAPTEXT-User'
$marker=Join-Path $dest '.waptext-personnel'
function Test-WaptextPresent {
    return ((Test-Path -LiteralPath $oldShortcut) -or (Test-Path -LiteralPath $dest) -or (Test-Path -LiteralPath $shortcut) -or (Test-Path -LiteralPath $reg))
}
if ((Test-WaptextPresent) -or (Get-Process -Name WAPTEXT -ErrorAction SilentlyContinue)) {
    throw 'Profil occupe. Installation de recette non lancee.'
}
# Liste fermee, comparee a Rust/build.rs dans Rust/tests/payload.rs.
$expected = @(
    'Licences-Rust.txt',
    'WAPTEXT-Gestion.exe',
    'WAPTEXT.exe',
    'Web/index.html',
    'WebView2/LICENSE.txt',
    'WebView2/NOTICE.txt',
    'WebView2Loader.dll',
    'waptext-cli.exe',
    'wapt_tools.json',
    'Aide/index.html',
    'Aide/GUIDE.html',
    'Aide/CONSOLE.html',
    'Aide/RECHERCHE-ET-LIENS.html',
    'Aide/TABLEAU-DE-BORD.html',
    'Aide/SUPERVISION.html',
    'Aide/SUIVRE-ET-PRESENTER.html',
    'Aide/POSTES.html',
    'Aide/FICHE-DU-POSTE.html',
    'Aide/AGIR-SUR-LE-POSTE.html',
    'Aide/CONNAITRE-LE-PARC.html',
    'Aide/CARTE.html',
    'Aide/CAMPAGNES.html',
    'Aide/DEPLOYER.html',
    'Aide/SUIVI-REQUETES.html',
    'Aide/ANNUAIRE.html',
    'Aide/ANNUAIRE-AU-QUOTIDIEN.html',
    'Aide/COMPTES-AD.html',
    'Aide/APPARTENANCES-AD.html',
    'Aide/COPIES-AD.html',
    'Aide/MIGRATION-HORS-LIGNE.html',
    'Aide/CONFIGURATION.html',
    'Aide/LIGNE-DE-COMMANDE.html'
)
$folders = @('Web', 'WebView2', 'Aide')
if ((Get-Item -LiteralPath $pack -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
    throw 'Lien ou jonction dans la distribution.'
}
$files = @(foreach ($dir in (@('') + $folders)) {
    $location = if ($dir) { Join-Path $pack $dir } else { $pack }
    foreach ($item in (Get-ChildItem -LiteralPath $location -Force)) {
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Lien ou jonction dans la distribution.'
        }
        if ($item.PSIsContainer) {
            if ($dir -or $item.Name -cnotin $folders) { throw 'Dossier inattendu.' }
            continue
        }
        $relative = if ($dir) { "$dir/$($item.Name)" } else { $item.Name }
        if ($relative -cnotin $expected -or !$item.Length) { throw 'Fichier inattendu ou vide.' }
        $item
    }
})
if ($files.Count -ne $expected.Count) { throw 'Distribution incomplete.' }
$setupHash=(Get-FileHash -LiteralPath $setupPath).Hash
function Invoke-WaptextSetup([string[]]$Options, [int]$ExpectedCode=0) {
    $job=Start-Process -FilePath $setupPath -ArgumentList $Options -PassThru
    if (!$job.WaitForExit(60000)) { throw 'Delai du setup depasse.' }
    if ($job.ExitCode -ne $ExpectedCode) { throw "Code du setup $($job.ExitCode), attendu $ExpectedCode" }
}
function New-WaptextTestLink([string]$Path) {
    if (Test-Path -LiteralPath $Path) { throw 'Nom de raccourci deja occupe.' }
    $shell=New-Object -ComObject WScript.Shell
    $link=$shell.CreateShortcut($Path)
    $link.TargetPath=Join-Path $dest 'WAPTEXT.exe'
    $link.WorkingDirectory=$dest
    $link.Arguments='--test-lien-personnalise'
    $link.Save()
    return (Get-FileHash -LiteralPath $Path).Hash
}
function Remove-WaptextTestLink([string]$Path, [string]$Digest) {
    if ((Test-Path -LiteralPath $Path) -and (Get-FileHash -LiteralPath $Path).Hash -ceq $Digest) {
        Remove-Item -LiteralPath $Path
    }
}
function Test-WaptextOwned {
    return ((Test-Path -LiteralPath $marker) -and
      ([IO.File]::ReadAllText($marker) -ceq "WAPTEXT/Windows/User/v1`n3.5-33") -and
      ((Get-FileHash -LiteralPath "$dest\Uninstall.exe").Hash -eq $setupHash))
}
try {
    foreach ($pass in 1,2) {
        if ($pass -eq 2) {
            # Reproduire le nom du raccourci de la version precedente.
            $original=(Get-FileHash -LiteralPath $shortcut).Hash
            Move-Item -LiteralPath $shortcut -Destination $oldShortcut
            # Meme cible, arguments differents. Le conflit doit conserver les deux fichiers.
            $custom=New-WaptextTestLink $shortcut
            try {
                Invoke-WaptextSetup -Options @('--silent') -ExpectedCode 1
                if ((Get-FileHash -LiteralPath $oldShortcut).Hash -cne $original) { throw 'Ancien lien modifie avant migration.' }
                if ((Get-FileHash -LiteralPath $shortcut).Hash -cne $custom) { throw 'Lien personnalise modifie.' }
                if (!(Test-WaptextOwned)) { throw 'Installation perdue apres conflit.' }
            } finally {
                Remove-WaptextTestLink $shortcut $custom
            }
        }
        Invoke-WaptextSetup @('--silent')
        if (Test-Path -LiteralPath $oldShortcut) { throw 'Ancien raccourci non migre.' }
        if (!(Test-WaptextOwned)) { throw 'Marqueur ou desinstalleur inattendu.' }
        if (!(Test-Path -LiteralPath $shortcut)) { throw 'Raccourci absent.' }
        if ($pass -eq 2 -and (Get-FileHash -LiteralPath $shortcut).Hash -cne $original) { throw 'Migration non conforme a l octet pres.' }
        $entry=Get-ItemProperty -LiteralPath $reg
        if ($entry.DisplayName -cne 'WAPTEXT' -or $entry.DisplayVersion -ne '3.5-33' -or $entry.InstallLocation -ne $dest) { throw 'Inscription incorrecte.' }
        foreach ($file in $files) {
            $to=Join-Path $dest $file.FullName.Substring($pack.Length+1)
            if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath $to).Hash) { throw 'Empreinte incorrecte.' }
        }
        "Installation $pass OK - $($files.Count) fichiers, raccourci et inscription"
    }
    $custom=New-WaptextTestLink $oldShortcut
    try {
        Invoke-WaptextSetup @('--uninstall','--silent')
        if ((Get-FileHash -LiteralPath $oldShortcut).Hash -cne $custom) { throw 'Lien personnalise perdu au retrait.' }
    } finally {
        Remove-WaptextTestLink $oldShortcut $custom
    }
} finally {
    if (Test-WaptextOwned) { Invoke-WaptextSetup @('--uninstall','--silent') }
}
if (Test-WaptextPresent) { throw 'Retrait incomplet.' }
'Retrait WAPTEXT OK'
