param(
    [long]$Handle,
    [ValidateSet('install', 'success')] [string]$Phase,
    [string]$Version
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$element = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Handle)
$scope = [System.Windows.Automation.TreeScope]::Descendants
$name = [System.Windows.Automation.AutomationElement]::NameProperty
$buttonCondition = [System.Windows.Automation.PropertyCondition]::new($name, 'Обновить сейчас')
$deadline = (Get-Date).AddSeconds(55)
$success = 'NEXORA обновлена до ' + $Version
do {
    $children = $element.FindAll($scope, [System.Windows.Automation.Condition]::TrueCondition)
    $names = @($children | ForEach-Object { $_.Current.Name })
    if ($Phase -eq 'success' -and ($names -contains $success)) {
        @{phase=$Phase; version=$Version; notification=$true; transport='UI Automation'} | ConvertTo-Json -Compress
        exit 0
    }
    if ($Phase -eq 'install' -and ($names -match [Regex]::Escape($Version))) {
        $button = $element.FindFirst($scope, $buttonCondition)
        if ($button) {
            $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            @{phase=$Phase; version=$Version; notification=$true; transport='UI Automation'} | ConvertTo-Json -Compress
            exit 0
        }
    }
    Start-Sleep -Milliseconds 350
} while ((Get-Date) -lt $deadline)
throw "Update UI did not show $Phase for $Version. Available controls: $($names | Select-Object -First 25 | Join-String -Separator ', ')"
