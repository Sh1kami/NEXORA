param([long]$Handle, [string]$RuntimePath, [string]$ManifestPath)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$window = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Handle)
$scope = [System.Windows.Automation.TreeScope]::Descendants

function Wait-Element([string]$Name, [int]$Seconds, [bool]$Enabled = $false) {
    $until = [DateTime]::UtcNow.AddSeconds($Seconds)
    do {
        $condition = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty,$Name)
        $items = $window.FindAll($scope,$condition)
        foreach ($item in $items) {
            if ((-not $Enabled) -or ($item.Current.IsEnabled -and $item.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button)) { return $item }
        }
        Start-Sleep -Milliseconds 400
    } while ([DateTime]::UtcNow -lt $until)
    throw "UI element did not appear: $Name"
}

function Invoke-Button([string]$Name,[int]$Seconds) {
    $button = Wait-Element $Name $Seconds $true
    try { $button.GetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern).ScrollIntoView() } catch {}
    $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}

function Write-UiState {
    foreach ($item in $window.FindAll($scope,[System.Windows.Automation.Condition]::TrueCondition)) {
        $name=$item.Current.Name
        if ($name) { Write-Output ("UI: {0} [{1}] enabled={2}" -f $name,$item.Current.ControlType.ProgrammaticName,$item.Current.IsEnabled) }
    }
}

$null=Wait-Element 'NEXORA AI' 40 $true
Start-Sleep -Seconds 3
if($env:NEXORA_QA_GAME -eq 'true') {
    Invoke-Button 'Простой' 10
    $null=Wait-Element 'GTA запущена' 30
    Invoke-Button 'Расширенный' 10
    Write-Output 'Game detection is active during managed model installation.'
}
for($attempt=0;$attempt -lt 3;$attempt++) {
    Invoke-Button 'NEXORA AI' 10
    try { $null=Wait-Element 'Локально · Ollama' 6; break } catch { if($attempt -eq 2){throw 'Assistant screen did not open'} }
}
$combined=$false
if (-not (Test-Path -LiteralPath $RuntimePath)) {
    try { $null=Wait-Element 'Установить локальный ИИ' 45; Invoke-Button 'Установить локальный ИИ' 30; $combined=$true }
    catch {
        Write-UiState
        try { Invoke-Button 'Скачать Ollama' 15 } catch { throw 'Neither managed installation button was enabled.' }
    }
    $until=[DateTime]::UtcNow.AddMinutes(9)
    while (-not (Test-Path -LiteralPath $RuntimePath)) {
        if ([DateTime]::UtcNow -gt $until) { throw 'Verified Ollama runtime installation timed out.' }
        Start-Sleep -Seconds 2
    }
}
Write-Output 'Managed Ollama installed by NEXORA wizard.'
if (-not (Test-Path -LiteralPath $ManifestPath)) {
    if (-not $combined) { Invoke-Button 'Скачать модель' 90 }
    $until=[DateTime]::UtcNow.AddMinutes(7)
    while (-not (Test-Path -LiteralPath $ManifestPath)) {
        if ([DateTime]::UtcNow -gt $until) { throw 'Ollama model download timed out.' }
        Start-Sleep -Seconds 2
    }
}
Invoke-Button 'Проверить модель' 90
$null = Wait-Element 'Модель отвечает' 180
Write-Output 'Downloaded model responded in CPU mode.'
