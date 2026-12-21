param([long]$Handle,[string]$Output,[string]$ManifestPath)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$window=[System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Handle)
$scope=[System.Windows.Automation.TreeScope]::Descendants
$nameProperty=[System.Windows.Automation.AutomationElement]::NameProperty
function Find-Control([string]$Name,[string]$Type='') {
  $condition=[System.Windows.Automation.PropertyCondition]::new($nameProperty,$Name)
  foreach($element in $window.FindAll($scope,$condition)) {
    if(!$Type -or $element.Current.ControlType.ProgrammaticName -eq ('ControlType.'+$Type)){return $element}
  }
}
function Invoke-Button([string]$Name) {
  $ready=[DateTime]::UtcNow.AddSeconds(25)
  do {
    $element=Find-Control $Name 'Button'
    if($element -and $element.Current.IsEnabled){break}
    Start-Sleep -Milliseconds 300
  } while([DateTime]::UtcNow -lt $ready)
  if(!$element -or !$element.Current.IsEnabled){throw "Button unavailable: $Name"}
  try{$element.GetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern).ScrollIntoView()}catch{}
  $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}
$cases=Get-Content -Raw (Join-Path $PSScriptRoot 'assistant_eval_cases.json')|ConvertFrom-Json
$results=@()
foreach($case in $cases){
  $entry=@{category=$case.category;question=$case.question;expect=$case.expect;followup=[bool]$case.followup}
  $start=[DateTime]::UtcNow
  try{
    if(!$case.followup -and (Find-Control 'Очистить диалог' 'Button')){Invoke-Button 'Очистить диалог';Start-Sleep -Milliseconds 400}
    $edit=Find-Control 'Задать вопрос' 'Edit'
    if(!$edit){throw 'Question input unavailable'}
    try{$edit.GetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern).ScrollIntoView()}catch{}
    $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($case.question)
    Invoke-Button 'Задать вопрос'
    Start-Sleep -Milliseconds 800
    $deadline=[DateTime]::UtcNow.AddSeconds(160)
    $idleSince=$null
    do{
      $answer=Find-Control 'Ответ помощника'
      $button=Find-Control 'Задать вопрос' 'Button'
      if($answer -and $button -and $button.Current.IsEnabled){break}
      if($button -and $button.Current.IsEnabled){
        if(!$idleSince){$idleSince=[DateTime]::UtcNow}
        elseif(([DateTime]::UtcNow-$idleSince).TotalSeconds -gt 4){throw 'Assistant returned to idle without displaying a result'}
      } else {$idleSince=$null}
      Start-Sleep -Milliseconds 400
    }while([DateTime]::UtcNow -lt $deadline)
    if(!$answer){throw 'Assistant did not display an answer'}
    $parts=@($answer.Current.Name)+@($answer.FindAll($scope,[System.Windows.Automation.Condition]::TrueCondition)|ForEach-Object{$_.Current.Name}|Where-Object{$_})
    $entry.result=@{accessibleText=($parts -join "`n")}
  }catch{$entry.error=$_.Exception.Message}
  $entry.elapsedMs=[int]([DateTime]::UtcNow-$start).TotalMilliseconds
  $results+=,$entry
  $results|ConvertTo-Json -Depth 8|Set-Content -LiteralPath $Output -Encoding utf8
  Write-Output "$($results.Count)/$($cases.Count)"
}
Invoke-Button 'Удалить модель'
Start-Sleep -Milliseconds 700
$buttons=$window.FindAll($scope,[System.Windows.Automation.PropertyCondition]::new($nameProperty,'Удалить модель'))
$confirmation=@($buttons|Where-Object{$_.Current.IsEnabled -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button})|Select-Object -Last 1
if(!$confirmation){throw 'Model deletion confirmation unavailable'}
$confirmation.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
$deadline=[DateTime]::UtcNow.AddSeconds(60)
while(Test-Path -LiteralPath $ManifestPath){if([DateTime]::UtcNow -gt $deadline){throw 'Model was not removed'};Start-Sleep -Milliseconds 500}
$deadline=[DateTime]::UtcNow.AddSeconds(60)
do{$download=Find-Control 'Скачать модель' 'Button';if($download -and $download.Current.IsEnabled){break};Start-Sleep -Milliseconds 500}while([DateTime]::UtcNow -lt $deadline)
# After deletion, the application may recommend another model for this runner.
# Select the exact model whose manifest was deleted before downloading again.
$selection=$window.FindAll($scope,[System.Windows.Automation.Condition]::TrueCondition)|Where-Object{$_.Current.ControlType -eq [System.Windows.Automation.ControlType]::ComboBox -and $_.Current.Name -like '*Qwen2.5*'}|Select-Object -First 1
if($selection){
  $pattern=$selection.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern)
  $pattern.Expand()
  $modelName='qwen2.5:'+(Split-Path -Leaf $ManifestPath)
  $option=$window.FindAll($scope,[System.Windows.Automation.Condition]::TrueCondition)|Where-Object{$_.Current.Name -like "$modelName*" -and $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::ListItem}|Select-Object -First 1
  if(!$option){throw 'Model selection unavailable'}
  $option.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
  Start-Sleep -Seconds 2
}
Invoke-Button 'Скачать модель'
$deadline=[DateTime]::UtcNow.AddMinutes(15)
while(!(Test-Path -LiteralPath $ManifestPath)){
  if([DateTime]::UtcNow -gt $deadline){
    $window.FindAll($scope,[System.Windows.Automation.Condition]::TrueCondition)|ForEach-Object{if($_.Current.Name){Write-Output "UI: $($_.Current.Name)"}}
    throw 'Model reinstall timed out'
  }
  Start-Sleep -Seconds 1
}
Write-Output 'Model deletion and repeat download verified.'
