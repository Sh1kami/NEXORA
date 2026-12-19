param([long]$Handle, [string]$RuntimePath, [string]$ManifestPath)
$ErrorActionPreference = 'Stop'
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
    $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}

Invoke-Button 'NEXORA AI' 40
$combined=$false
if (-not (Test-Path -LiteralPath $RuntimePath)) {
    try { Invoke-Button 'Установить локальный ИИ' 20; $combined=$true }
    catch { Invoke-Button 'Скачать Ollama' 45 }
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
