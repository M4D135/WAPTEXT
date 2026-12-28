# Banc Windows uniquement. Installation individuelle sur un profil libre.
# Aucun ajout de paquet WAPT et aucune connexion au serveur.
param([Parameter(Mandatory=$true)][string]$Setup, [Parameter(Mandatory=$true)][string]$Payload)
$ErrorActionPreference='Stop'
$setupPath=(Resolve-Path -LiteralPath $Setup).Path
$pack=(Resolve-Path -LiteralPath $Payload).Path
$dest=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\WAPTEXT'
$shortcut=Join-Path ([Environment]::GetFolderPath('Programs')) 'WAPTEXT personnel.lnk'
$reg='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DEMO00-WAPTEXT-User'
$marker=Join-Path $dest '.waptext-personnel'
function Test-WaptextPresent {
    return ((Test-Path -LiteralPath $dest) -or (Test-Path -LiteralPath $shortcut) -or (Test-Path -LiteralPath $reg))
}
if ((Test-WaptextPresent) -or (Get-Process -Name WAPTEXT -ErrorAction SilentlyContinue)) {
    throw 'Profil occupe. Installation de recette non lancee.'
}
$files=@(Get-ChildItem -LiteralPath $pack -File -Recurse -Force)
if ($files.Count -ne 9) { throw 'Distribution inattendue.' }
$setupHash=(Get-FileHash -LiteralPath $setupPath).Hash
function Invoke-WaptextSetup([string[]]$Options) {
    $job=Start-Process -FilePath $setupPath -ArgumentList $Options -PassThru
    if (!$job.WaitForExit(60000)) { throw 'Delai du setup depasse.' }
    if ($job.ExitCode -ne 0) { throw "Code du setup $($job.ExitCode)" }
}
function Test-WaptextOwned {
    return ((Test-Path -LiteralPath $marker) -and
      ([IO.File]::ReadAllText($marker) -ceq "WAPTEXT/Windows/User/v1`n3.5-1") -and
      ((Get-FileHash -LiteralPath "$dest\Uninstall.exe").Hash -eq $setupHash))
}
try {
    foreach ($pass in 1,2) {
        Invoke-WaptextSetup @('--silent')
        if (!(Test-WaptextOwned)) { throw 'Marqueur ou desinstalleur inattendu.' }
        if (!(Test-Path -LiteralPath $shortcut)) { throw 'Raccourci absent.' }
        $entry=Get-ItemProperty -LiteralPath $reg
        if ($entry.DisplayVersion -ne '3.5-1' -or $entry.InstallLocation -ne $dest) { throw 'Inscription incorrecte.' }
        foreach ($file in $files) {
            $to=Join-Path $dest $file.FullName.Substring($pack.Length+1)
            if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath $to).Hash) { throw 'Empreinte incorrecte.' }
        }
        "Installation $pass OK - 9 fichiers, raccourci et inscription"
    }
} finally {
    if (Test-WaptextOwned) { Invoke-WaptextSetup @('--uninstall','--silent') }
}
if (Test-WaptextPresent) { throw 'Retrait incomplet.' }
'Retrait personnel OK'
