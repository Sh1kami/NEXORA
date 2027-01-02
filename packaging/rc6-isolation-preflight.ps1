# Synthetic hosted Windows isolation experiment. Never runs NEXORA or any real API.
param([ValidateSet('controller','probe')][string]$Mode='controller',
      [string]$Root='',[string]$Phase='', [string]$ExpectedSid='',
      [string]$EndpointFile='', [string]$WfpFixture='', [string]$WfpExpectedSha256='')
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
function Need([bool]$Value,[string]$Category) { if(-not $Value){throw $Category} }
function IsHosted {
    return ($env:RUNNER_ENVIRONMENT -ceq 'github-hosted' -and $env:GITHUB_ACTIONS -ceq 'true' -and
      $env:RUNNER_OS -ceq 'Windows' -and $env:GITHUB_REPOSITORY -ceq 'Sh1kami/NEXORA' -and
      $env:GITHUB_REPOSITORY_ID -ceq '1493284579' -and $env:GITHUB_REF -ceq 'refs/heads/main' -and
      $env:GITHUB_EVENT_NAME -ceq 'workflow_dispatch' -and $env:GITHUB_RUN_ATTEMPT -ceq '1')
}
function Connect-Local([string]$Address,[int]$Port) {
    $ip=[Net.IPAddress]::Parse($Address)
    $client=[Net.Sockets.TcpClient]::new($ip.AddressFamily)
    try {
        $task=$client.ConnectAsync($ip,$Port)
        if(-not $task.Wait(2000)){return 'deadline'}
        if($client.Connected){return 'connected'}
        return 'unexpected'
    } catch {
        $cause=$_.Exception.GetBaseException()
        if($cause -is [Net.Sockets.SocketException]){
           if($cause.SocketErrorCode -eq [Net.Sockets.SocketError]::AccessDenied){return 'access-denied'}
           if($cause.SocketErrorCode -eq [Net.Sockets.SocketError]::TimedOut){return 'timeout'}
        }
        return 'unexpected'
    } finally {$client.Dispose()}
}
function DesktopWitness {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class QAStation {
 [DllImport("user32.dll")] static extern IntPtr GetProcessWindowStation();
 [DllImport("user32.dll")] static extern IntPtr GetThreadDesktop(uint tid);
 [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
 [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
 [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool OpenProcessToken(IntPtr process,uint access,out IntPtr token);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool GetTokenInformation(IntPtr token,int type,out int value,int length,out int returned);
 public static bool Elevated(){IntPtr t;if(!OpenProcessToken(GetCurrentProcess(),8,out t))throw new InvalidOperationException("token");try{int v,n;if(!GetTokenInformation(t,20,out v,4,out n)||n!=4)throw new InvalidOperationException("elevation");return v!=0;}finally{CloseHandle(t);}}
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool GetUserObjectInformationW(IntPtr h,int index,StringBuilder s,uint len,out uint need);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string name);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr CreateDesktop(string name,IntPtr dev,IntPtr dm,uint flags,uint access,IntPtr sa);
 [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr h);
 static string Name(IntPtr h){var s=new StringBuilder(256);uint n;if(h==IntPtr.Zero||!GetUserObjectInformationW(h,2,s,512,out n))return "";return s.ToString();}
 public static bool Default(){return Name(GetProcessWindowStation()).Equals("WinSta0",StringComparison.OrdinalIgnoreCase)&&Name(GetThreadDesktop(GetCurrentThreadId())).Equals("Default",StringComparison.OrdinalIgnoreCase);}
 public static bool Private(){string n="NexoraSynthetic-"+Guid.NewGuid().ToString("N");IntPtr h=CreateDesktop(n,IntPtr.Zero,IntPtr.Zero,0,0x01ff,IntPtr.Zero);if(h==IntPtr.Zero)return false;try{return Name(h)==n;}finally{CloseDesktop(h);}}
}
'@
    return @{elevated=[QAStation]::Elevated();default=[QAStation]::Default();tray=([QAStation]::FindWindow('Shell_TrayWnd',$null) -ne [IntPtr]::Zero);private_desktop_creation=[QAStation]::Private()}
}
if($Mode -ceq 'probe') {
    try {
        # This child is launched only by the hosted controller. No product or external addresses.
        Need ($Phase -cin @('baseline','blocked')) 'phase'
        $ident=[Security.Principal.WindowsIdentity]::GetCurrent()
        $principal=[Security.Principal.WindowsPrincipal]::new($ident)
        Need ($ident.User.Value -ceq $ExpectedSid) 'identity'
        Need (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) 'admin'
        # Medium integrity SID; not elevated. Fail if groups cannot be read.
        $groups=@(whoami.exe /groups /fo csv /nh | ConvertFrom-Csv -Header Name,Type,Sid,Attributes | ForEach-Object Sid)
        Need (($groups -contains 'S-1-16-8192') -and -not ($groups -contains 'S-1-16-12288') -and -not ($groups -contains 'S-1-16-16384')) 'integrity'
        $desk=DesktopWitness
        Need (-not $desk.elevated -and $desk.default -and $desk.tray -and $desk.private_desktop_creation) 'desktop/token'
        $profile=[Environment]::GetFolderPath([Environment+SpecialFolder]::UserProfile)
        $local=[Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData)
        # Exact profile SID is checked by the controller via ProfileList. No fake USERPROFILE.
        Need ((Test-Path -LiteralPath $profile -PathType Container) -and $local.StartsWith($profile+'\',[StringComparison]::OrdinalIgnoreCase)) 'profile'
        $registry='HKCU:\Software\NexoraSyntheticIsolation'
        Need (-not (Test-Path -LiteralPath $registry)) 'fresh hkcu'
        New-Item -Path $registry | Out-Null
        try {
            Set-ItemProperty -LiteralPath $registry -Name Marker -Value 'synthetic'
            Need ((Get-ItemProperty -LiteralPath $registry -Name Marker).Marker -ceq 'synthetic') 'hkcu write'
        } finally {Remove-Item -LiteralPath $registry -ErrorAction Stop}
        $denied=$false
        try {[void][IO.File]::ReadAllText((Join-Path $Root 'sealed\runner-sentinel.txt'))}
        catch [UnauthorizedAccessException] {$denied=$true}
        Need $denied 'runner acl'
        $w=Join-Path $Root 'work\synthetic.txt';[IO.File]::WriteAllText($w,'synthetic')
        Need ([IO.File]::ReadAllText($w) -ceq 'synthetic') 'fixture acl'
        Remove-Item -LiteralPath $w
        # Controller supplies only its own local listener addresses, not arbitrary remote services.
        # A top-level JSON array is emitted differently by Windows PowerShell 5.1.
        # Use a named array property so the four fixtures retain their exact shape.
        $doc=ConvertFrom-Json -InputObject (Get-Content -LiteralPath $EndpointFile -Raw)
        Need ($doc -is [pscustomobject] -and ((@($doc.PSObject.Properties.Name | Sort-Object) -join ',') -ceq 'endpoints,schema') -and $doc.schema -eq 1) 'endpoints schema'
        $rows=$doc.endpoints
        Need ($rows -is [array] -and $rows.Count -eq 4) 'endpoints schema'
        $results=@{}
        foreach($r in $rows){
            Need ($r.name -cin @('loop4','loop6','local4','local6') -and -not $results.ContainsKey($r.name)) 'endpoint'
            $ip=[Net.IPAddress]::Parse($r.address)
            Need (($r.name.EndsWith('4') -and $ip.AddressFamily -eq [Net.Sockets.AddressFamily]::InterNetwork) -or ($r.name.EndsWith('6') -and $ip.AddressFamily -eq [Net.Sockets.AddressFamily]::InterNetworkV6)) 'family'
            Need ([Net.IPAddress]::IsLoopback($ip) -eq $r.name.StartsWith('loop')) 'loopback mapping'
            if($r.name -ceq 'loop4'){Need ($ip.Equals([Net.IPAddress]::Parse('127.0.0.1'))) 'loopback mapping'}
            if($r.name -ceq 'loop6'){Need ($ip.Equals([Net.IPAddress]::Parse('::1'))) 'loopback mapping'}
            if(-not $r.name.StartsWith('loop')){
                $family=if($r.name.EndsWith('4')){'IPv4'}else{'IPv6'}
                $matches=@(Get-NetIPAddress -AddressFamily $family -AddressState Preferred | Where-Object {
                  $localIp=[Net.IPAddress]::Parse($_.IPAddress)
                  if($localIp.IsIPv6LinkLocal){$localIp.ScopeId=$_.InterfaceIndex}
                  $localIp.Equals($ip)
                })
                Need ($matches.Count -ge 1) 'not an assigned local address'
            }
            Need ($r.port -ge 1024 -and $r.port -le 65535) 'port'
            $results[$r.name]=Connect-Local $r.address $r.port
        }
        Need ($results.loop4 -ceq 'connected' -and $results.loop6 -ceq 'connected') 'loopback unavailable'
        if($Phase -ceq 'baseline'){Need ($results.local4 -ceq 'connected' -and $results.local6 -ceq 'connected') 'nonloopback baseline unavailable'}
        else {Need ($results.local4 -cin @('access-denied') -and $results.local6 -cin @('access-denied')) 'nonloopback block not witnessed'}
        [ordered]@{schema=2;phase=$Phase;standard_user=$true;medium_integrity=$true;not_elevated=$true;default_desktop=$true;explorer_tray=$true;private_desktop_creation=$true;actual_profile=$true;hkcu_fixture=$true;runner_sentinel_denied=$true;fixture_acl=$true;loop4=$results.loop4;loop6=$results.loop6;local4=$results.local4;local6=$results.local6;session=[Diagnostics.Process]::GetCurrentProcess().SessionId} | ConvertTo-Json -Compress
        exit 0
    } catch {
        $category=$_.Exception.Message
        $known=@('phase','identity','admin','integrity','desktop/token','profile','fresh hkcu','hkcu write','runner acl','fixture acl','endpoints schema','endpoint','family','loopback mapping','not an assigned local address','port','loopback unavailable','nonloopback baseline unavailable','nonloopback block not witnessed','token','elevation')
        if($category -cnotin $known){$category='other'}
        Write-Output ('PROBE_FAILED category='+$category);exit 1
    }
}
# Controller only; no changes on the owner's PC or self-hosted runner.
Need (IsHosted) 'hosted context'
Need ($env:GITHUB_SHA -cmatch '^[0-9a-f]{40}$' -and $env:GITHUB_SHA -ceq $env:APPROVED_CONTROLLER_SHA -and $env:GITHUB_SHA -ceq $env:GITHUB_WORKFLOW_SHA) 'approval'
$controllerDesktop=DesktopWitness
Need ($controllerDesktop.elevated -and $controllerDesktop.default -and $controllerDesktop.tray) 'controller interactive session'
Write-Output ('CONTROLLER_ELEVATION actual='+$controllerDesktop.elevated.ToString().ToLowerInvariant())
$stage='setup'
$ok=$false;$clean=$false;$user=$null;$sid=$null;$base=$null;$children=@();$listeners=@();$ruleNames=@();$baseline=$null;$blocked=$null;$wfp=$null;$wfpErr=$null;$wfpOut=$null;$wfpReady=$false;$wfpStage='not-started';$wfpCleanupStage='not-started'
$nonce=[Guid]::NewGuid().ToString('N')
$account='NexQA'+$nonce.Substring(0,12)
$runnerSid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$admin=[Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
Need ($admin.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) 'controller must manage fixture account'
function Set-ExactAcl([string]$Path,[string]$QaRights) {
    $acl=[Security.AccessControl.DirectorySecurity]::new()
    $acl.SetAccessRuleProtection($true,$false)
    foreach($pair in @(@($runnerSid,'FullControl'),@('S-1-5-18','FullControl'),@('S-1-5-32-544','FullControl'))){
      $rule=[Security.AccessControl.FileSystemAccessRule]::new([Security.Principal.SecurityIdentifier]::new($pair[0]),$pair[1],'ContainerInherit,ObjectInherit','None','Allow')
      $acl.AddAccessRule($rule)
    }
    if($QaRights){
       $rule=[Security.AccessControl.FileSystemAccessRule]::new([Security.Principal.SecurityIdentifier]::new($sid),$QaRights,'ContainerInherit,ObjectInherit','None','Allow')
       $acl.AddAccessRule($rule)
    }
    Set-Acl -LiteralPath $Path -AclObject $acl
    Need ((Get-Acl -LiteralPath $Path).AreAccessRulesProtected) 'acl inheritance'
}
function Witness-ProbeAccepts([string]$Which) {
    Need ($listeners.Count -eq 4 -and $endpoints.Count -eq 4) 'listener count'
    for($i=0;$i -lt $endpoints.Count;$i++){
        $row=$endpoints[$i];$listener=$listeners[$i]
        $count=0
        while($listener.Pending()){
           Need ($count -lt 4) 'unexpected connection backlog'
           $accepted=$listener.AcceptTcpClient()
           try{Need ($accepted.Client.LocalEndPoint.Equals($listener.LocalEndpoint)) 'wrong accepting listener';$count++}finally{$accepted.Dispose()}
        }
        $expected=if($Which -ceq 'baseline' -or $row.name.StartsWith('loop')){1}else{0}
        Need ($count -eq $expected) 'unexpected accepted probe socket count'
    }
}
function Witness-ControllerListeners {
    Need ($listeners.Count -eq 4 -and $endpoints.Count -eq 4) 'listener count'
    for($i=0;$i -lt $endpoints.Count;$i++){
       $row=$endpoints[$i];$listener=$listeners[$i]
       $ip=[Net.IPAddress]::Parse($row.address)
       Need ($listener.Server.IsBound -and $listener.LocalEndpoint.Port -eq $row.port -and $listener.LocalEndpoint.Address.Equals($ip)) 'listener binding'
       Need (-not $listener.Pending()) 'unexpected listener connection'
       $client=[Net.Sockets.TcpClient]::new($ip.AddressFamily)
       try{
           $connect=$client.ConnectAsync($ip,$row.port)
           Need ($connect.Wait(2000) -and $client.Connected) 'runner positive control'
           $clock=[Diagnostics.Stopwatch]::StartNew()
           while(-not $listener.Pending() -and $clock.ElapsedMilliseconds -lt 2000){Start-Sleep -Milliseconds 10}
           Need ($listener.Pending()) 'runner listener did not witness socket'
           $accepted=$listener.AcceptTcpClient()
           try{
               Need ($accepted.Client.RemoteEndPoint.Equals($client.Client.LocalEndPoint) -and $accepted.Client.LocalEndPoint.Equals($client.Client.RemoteEndPoint)) 'runner socket tuple'
           }finally{$accepted.Dispose()}
       }finally{$client.Dispose()}
       Need (-not $listener.Pending()) 'unexpected listener connection'
    }
}
function Start-WfpFixture {
    $script:wfpStage='verify-sealed-hash'
    $sealed=Join-Path $base 'sealed\wfp-fixture.exe'
    Need ((Get-FileHash -LiteralPath $sealed -Algorithm SHA256).Hash.ToLowerInvariant() -ceq $WfpExpectedSha256) 'wfp sealed hash'
    $script:wfpStage='configure-helper'
    $info=[Diagnostics.ProcessStartInfo]::new()
    $info.FileName=$sealed;$info.Arguments="$account $sid";$info.WorkingDirectory="$base\sealed"
    $info.UseShellExecute=$false;$info.RedirectStandardInput=$true;$info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
    $info.EnvironmentVariables.Clear()
    foreach($key in @('SystemRoot','WINDIR','SystemDrive','RUNNER_ENVIRONMENT','RUNNER_OS','GITHUB_ACTIONS','GITHUB_REPOSITORY','GITHUB_REPOSITORY_ID','GITHUB_REF','GITHUB_EVENT_NAME','GITHUB_RUN_ATTEMPT','GITHUB_SHA','GITHUB_WORKFLOW_SHA','APPROVED_CONTROLLER_SHA')) {
      $value=[Environment]::GetEnvironmentVariable($key);if($value){$info.EnvironmentVariables[$key]=$value}
    }
    # .NET Framework inherits Console.InputEncoding for redirected StandardInput.
    # The helper's exact STOP+EOF protocol must never include an encoding preamble.
    $script:wfpStage='input-encoding'
    $inputEncoding=[Console]::InputEncoding
    try{
       [Console]::InputEncoding=[Text.UTF8Encoding]::new($false)
       $script:wfpStage='process-start'
       $script:wfp=[Diagnostics.Process]::Start($info)
    }finally{[Console]::InputEncoding=$inputEncoding}
    $script:wfpStage='ready-pipe'
    $script:wfpErr=$wfp.StandardError.ReadToEndAsync()
    $read=$wfp.StandardOutput.ReadLineAsync()
    $script:wfpStage='ready-deadline'
    Need ($read.Wait(15000)) 'wfp ready deadline'
    $script:wfpStage='ready-line'
    if($read.Result -cmatch '^WFP_DIAGNOSTIC stage=(account-description|account-flags|account-lookup|account-name|account-shape|account-sid|add-connect-v4|add-connect-v6|add-recv-v4|add-recv-v6|controller-elevation-read|controller-elevation-value|controller-token-identity|controller-token-open|controller-token-read|controller-token-size|descriptor-convert|descriptor-exact|engine-open|exact-account|filter-guid|hosted-guard|read-connect-v4|read-connect-v6|read-recv-v4|read-recv-v6|sd-ace-mask|sd-ace-read|sd-ace-sid|sd-ace-size|sd-ace-type|sd-control-flags|sd-control-read|sd-dacl-read|sd-dacl-shape|sd-invalid|sd-length|sd-sacl-present|sd-sacl-read|stdin-pipe|sublayer-add|sublayer-guid|sublayer-readback|transaction-begin|transaction-commit) code=[0-9]{1,10}$'){Write-Host $read.Result}
    if($read.Result -cne 'WFP_READY count=4'){
       # Collect only short, independently allowlisted cleanup witnesses after an
       # early diagnostic line; never forward arbitrary stdout or stderr.
       if($wfp.WaitForExit(2000)){
          Write-Host ('WFP_HELPER_EXIT code='+$wfp.ExitCode)
          $rest=$wfp.StandardOutput.ReadToEndAsync()
          if($rest.Wait(3000) -and $rest.Result.Length -le 4096){
             foreach($line in @($rest.Result -split '\r?\n')){
                if($line -cmatch '^WFP_CLEANUP_PROOF state=(removed|no-engine)$' -or $line -ceq 'WFP_CLEANUP_FAILED'){Write-Host $line}
             }
          }
       }
       throw 'wfp readiness'
    }
    Need (-not $wfp.HasExited) 'wfp early exit'
    $script:wfpOut=$wfp.StandardOutput.ReadToEndAsync()
    $script:wfpReady=$true;$script:wfpStage='ready'
}
function Assert-WfpAlive {
    Need ($wfpReady -and $null -ne $wfp -and -not $wfp.HasExited) 'wfp lease lost'
}
function Run-Probe([string]$Which) {
    $info=[Diagnostics.ProcessStartInfo]::new()
    $info.FileName="$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
    $info.Arguments="-NoLogo -NoProfile -NonInteractive -File `"$base\control\probe.ps1`" -Mode probe -Root `"$base`" -Phase $Which -ExpectedSid $sid -EndpointFile `"$base\control\endpoints.json`""
    $info.WorkingDirectory="$base\work";$info.UseShellExecute=$false
    $info.UserName=$account;$info.Domain=$env:COMPUTERNAME;$info.Password=$password;$info.LoadUserProfile=$true
    $info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
    $info.EnvironmentVariables.Clear()
    foreach($key in @('SystemRoot','WINDIR','ComSpec','SystemDrive','PATHEXT','OS','PROCESSOR_ARCHITECTURE')){
       $value=[Environment]::GetEnvironmentVariable($key);if($value){$info.EnvironmentVariables[$key]=$value}
    }
    $info.EnvironmentVariables['PATH']="$env:SystemRoot\System32;$env:SystemRoot\System32\WindowsPowerShell\v1.0"
    $info.EnvironmentVariables['TEMP']="$base\work";$info.EnvironmentVariables['TMP']="$base\work"
    if($Which -ceq 'blocked'){Assert-WfpAlive}
    $process=[Diagnostics.Process]::Start($info);$script:children+=@($process)
    $out=$process.StandardOutput.ReadToEndAsync();$err=$process.StandardError.ReadToEndAsync()
    if($Which -ceq 'blocked'){
       $clock=[Diagnostics.Stopwatch]::StartNew()
       try {
          do {
              Assert-WfpAlive
              if($process.WaitForExit(100)){break}
              Need ($clock.ElapsedMilliseconds -lt 60000) 'probe timeout'
          } while($true)
          Assert-WfpAlive
       } catch {
          if(-not $process.HasExited){$process.Kill();Need ($process.WaitForExit(5000)) 'probe kill on lease loss'}
          throw
       }
    }else{Need ($process.WaitForExit(60000)) 'probe timeout'}
    Need ($out.Wait(3000) -and $err.Wait(3000) -and $out.Result.Length -le 4096 -and $err.Result.Length -le 4096) 'probe output'
    if($process.ExitCode -ne 0){
      $line=$out.Result.Trim()
      if($line -cmatch '^PROBE_FAILED category=(phase|identity|admin|integrity|desktop/token|profile|fresh hkcu|hkcu write|runner acl|fixture acl|endpoints schema|endpoint|family|loopback mapping|not an assigned local address|port|loopback unavailable|nonloopback baseline unavailable|nonloopback block not witnessed|token|elevation|other)$'){Write-Host $line}
      throw 'probe failed'
    }
    Need ($err.Result.Length -eq 0) 'probe stderr'
    $r=$out.Result | ConvertFrom-Json
    $expected=@('schema','phase','standard_user','medium_integrity','not_elevated','default_desktop','explorer_tray','private_desktop_creation','actual_profile','hkcu_fixture','runner_sentinel_denied','fixture_acl','loop4','loop6','local4','local6','session')
    Need ((@($r.PSObject.Properties.Name | Sort-Object) -join ',') -ceq (@($expected | Sort-Object) -join ',')) 'probe schema'
    Need ($r.schema -eq 2 -and $r.phase -ceq $Which -and $r.session -eq [Diagnostics.Process]::GetCurrentProcess().SessionId) 'session'
    foreach($k in $expected | Where-Object {$_ -notin @('schema','phase','loop4','loop6','local4','local6','session')}){Need ($r.$k -is [bool] -and $r.$k) 'probe witness'}
    foreach($k in @('loop4','loop6')){Need ($r.$k -ceq 'connected') 'network witness'}
    foreach($k in @('local4','local6')){if($Which -ceq 'baseline'){Need ($r.$k -ceq 'connected') 'network witness'}else{Need ($r.$k -cin @('access-denied')) 'network witness'}}
    Witness-ProbeAccepts $Which
    Write-Host ('LOCAL_TCP phase='+$Which+' loop4='+$r.loop4+' loop6='+$r.loop6+' local4='+$r.local4+' local6='+$r.local6)
    return $r
}
try {
    # No persisted plaintext password, no output of account identifiers.
    $secret='Q!a9-'+[Guid]::NewGuid().ToString('N')+[Guid]::NewGuid().ToString('N')
    $password=ConvertTo-SecureString $secret -AsPlainText -Force;Remove-Variable secret
    Need (-not (Get-LocalUser -Name $account -ErrorAction SilentlyContinue)) 'account collision'
    $user=New-LocalUser -Name $account -Password $password -Description 'Disposable Nexora synthetic hosted preflight'
    $sid=$user.SID.Value
    $admins=Get-LocalGroup -SID ([Security.Principal.SecurityIdentifier]::new('S-1-5-32-544'))
    Need (@(Get-LocalGroupMember -Group $admins | Where-Object {$_.SID.Value -ceq $sid}).Count -eq 0) 'fixture must not have admin membership'
    $usersGroup=Get-LocalGroup -SID ([Security.Principal.SecurityIdentifier]::new('S-1-5-32-545'))
    $member=@(Get-LocalGroupMember -Group $usersGroup | Where-Object {$_.SID.Value -ceq $sid})
    if($member.Count -eq 0){Add-LocalGroupMember -Group $usersGroup -Member $user}
    Need (@(Get-LocalGroupMember -Group $usersGroup | Where-Object {$_.SID.Value -ceq $sid}).Count -eq 1) 'fixture Users membership'
    $base=Join-Path (Resolve-Path -LiteralPath $env:RUNNER_TEMP).Path ('nexqa-'+$nonce)
    Need (-not (Test-Path -LiteralPath $base)) 'fixture collision'
    New-Item -ItemType Directory -Path $base | Out-Null
    $ancestor=Get-Item -LiteralPath $base
    while($ancestor){Need (-not ($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint)) 'reparse ancestor';$ancestor=$ancestor.Parent}
    Set-ExactAcl $base 'ReadAndExecute'
    foreach($d in @('sealed','control','work')){New-Item -ItemType Directory -Path (Join-Path $base $d)|Out-Null}
    Set-ExactAcl "$base\sealed" '';Set-ExactAcl "$base\control" 'ReadAndExecute';Set-ExactAcl "$base\work" 'Modify'
    [IO.File]::WriteAllText("$base\sealed\runner-sentinel.txt",'synthetic secret sentinel')
    Copy-Item -LiteralPath $PSCommandPath -Destination "$base\control\probe.ps1"
    Need ((Get-FileHash -LiteralPath $PSCommandPath).Hash -ceq (Get-FileHash -LiteralPath "$base\control\probe.ps1").Hash) 'script copy'
    Need ($account -cmatch '^NexQA[0-9a-f]{12}$' -and $sid -cmatch '^S-1-5-21-[0-9]+-[0-9]+-[0-9]+-[0-9]+$') 'wfp scope'
    Need ($WfpFixture -and $WfpFixture -ceq (Join-Path (Resolve-Path -LiteralPath $env:RUNNER_TEMP).Path 'rc6-wfp-fixture.exe')) 'wfp exact path'
    $exe=Get-Item -LiteralPath $WfpFixture
    Need (-not ($exe.Attributes -band [IO.FileAttributes]::ReparsePoint) -and $exe.Length -gt 0) 'wfp artifact'
    Need ($WfpExpectedSha256 -cmatch '^[a-f0-9]{64}$' -and (Get-FileHash -LiteralPath $exe.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -ceq $WfpExpectedSha256) 'wfp provenance hash'
    $sealed=Join-Path $base 'sealed\wfp-fixture.exe'
    Copy-Item -LiteralPath $exe.FullName -Destination $sealed
    Need ((Get-FileHash -LiteralPath $sealed).Hash -ceq (Get-FileHash -LiteralPath $exe.FullName).Hash) 'wfp copy'
    # Only listeners on addresses assigned locally to this disposable VM.
    $stage='local-fixture'
    $v4=@(Get-NetIPAddress -AddressFamily IPv4 -AddressState Preferred | Where-Object {$_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*'} | Sort-Object InterfaceIndex)
    $v6=@(Get-NetIPAddress -AddressFamily IPv6 -AddressState Preferred | Where-Object {$_.IPAddress -ne '::1' -and $_.IPAddress -ne '::'} | Sort-Object InterfaceIndex)
    Need ($v4.Count -gt 0 -and $v6.Count -gt 0) 'local IPv4/IPv6 fixture unavailable'
    $six=[Net.IPAddress]::Parse($v6[0].IPAddress)
    if($six.IsIPv6LinkLocal){$six.ScopeId=$v6[0].InterfaceIndex}
    $addresses=[ordered]@{loop4='127.0.0.1';loop6='::1';local4=$v4[0].IPAddress;local6=$six.ToString()}
    $endpoints=@()
    foreach($name in $addresses.Keys){
       $ip=[Net.IPAddress]::Parse($addresses[$name])
       $listener=[Net.Sockets.TcpListener]::new($ip,0)
       $listener.Start(8);$listeners+=@($listener)
       $endpoints+=@([ordered]@{name=$name;address=$ip.ToString();port=$listener.LocalEndpoint.Port})
    }
    ConvertTo-Json -InputObject ([ordered]@{schema=1;endpoints=$endpoints}) -Depth 5 -Compress | Set-Content -LiteralPath "$base\control\endpoints.json" -Encoding UTF8
    $stage='baseline';Witness-ControllerListeners;$baseline=Run-Probe 'baseline';Witness-ControllerListeners
    $profileEntry="HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\$sid"
    Need (Test-Path -LiteralPath $profileEntry) 'profile SID missing'
    Need (-not (Test-Path -LiteralPath 'HKCU:\Software\NexoraSyntheticIsolation')) 'runner HKCU contamination'
    # Scope both inbound and outbound block to the *new synthetic account* only.
    # Exclude loopback; user-scoped WFP behavior is exactly what the experiment tests.
    $stage='firewall'
    $sddl="D:(A;;CC;;;$sid)"
    $remote=@('0.0.0.0-126.255.255.255','128.0.0.0-255.255.255.255','::','::2-ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff')
    $profiles=@(Get-NetFirewallProfile -PolicyStore ActiveStore)
    Need ($profiles.Count -eq 3 -and @($profiles | Where-Object {-not $_.Enabled}).Count -eq 0) 'firewall disabled'
    foreach($direction in @('Inbound','Outbound')){
       $name='NexoraSynthetic-'+$nonce+'-'+$direction;$ruleNames+=@($name)
       New-NetFirewallRule -Name $name -DisplayName $name -Direction $direction -Action Block -Enabled True -Profile Any -LocalUser $sddl -RemoteAddress $remote | Out-Null
       $rule=Get-NetFirewallRule -PolicyStore ActiveStore -Name $name
       Need ($rule.Action -eq 'Block' -and $rule.Enabled -eq 'True' -and $rule.Direction -eq $direction) 'effective rule'
       $security=$rule | Get-NetFirewallSecurityFilter
       Need ($security.LocalUser -ceq $sddl) 'effective local user'
       $filter=$rule | Get-NetFirewallAddressFilter
       Need (@($filter.RemoteAddress).Count -ge 4 -and -not ($filter.RemoteAddress -contains 'Any')) 'effective addresses'
    }
    $stage='wfp';Start-WfpFixture;Assert-WfpAlive
    $stage='blocked';Witness-ControllerListeners;Assert-WfpAlive;$blocked=Run-Probe 'blocked';Assert-WfpAlive;Witness-ControllerListeners;Assert-WfpAlive
    $ok=$true
} catch {
    if($stage -ceq 'wfp'){Write-Output ('WFP_PARENT_PHASE phase='+$wfpStage)}
    Write-Output ('ISOLATION_PREFLIGHT_FAILED stage='+$stage)
}
finally {
    $stage='cleanup'
    $clean=$true
    foreach($p in $children){try {if(-not $p.HasExited){$p.Kill();Need ($p.WaitForExit(5000)) 'child cleanup'};$p.Dispose()}catch{$clean=$false}}
    foreach($l in $listeners){try{$l.Stop()}catch{$clean=$false}}
    # Keep the firewall in force until processes/profile/account are gone.
    if($sid){
       try{
         # Only read inventory; never terminate arbitrary processes by name.
         $fullName=$env:COMPUTERNAME+'\'+$account
         $owners=@(Get-Process -IncludeUserName -ErrorAction Stop | Where-Object {$_.UserName -ieq $fullName})
         Need ($owners.Count -eq 0) 'synthetic user processes remain'
       }catch{$clean=$false;Write-Output 'CLEANUP_WITNESS_FAILED phase=process-inventory'}
       try {
         $profile=Get-CimInstance Win32_UserProfile -Filter "SID='$sid'" -ErrorAction Stop
         if($profile){Need (-not $profile.Loaded) 'profile loaded';$profile | Remove-CimInstance}
         Need (-not (Get-CimInstance Win32_UserProfile -Filter "SID='$sid'")) 'profile cleanup'
       } catch {$clean=$false;Write-Output 'CLEANUP_WITNESS_FAILED phase=profile'}
       try {
         Remove-LocalUser -SID ([Security.Principal.SecurityIdentifier]::new($sid))
         Need (-not (Get-LocalUser -SID ([Security.Principal.SecurityIdentifier]::new($sid)) -ErrorAction SilentlyContinue)) 'account cleanup'
       } catch {$clean=$false;Write-Output 'CLEANUP_WITNESS_FAILED phase=account'}
    }
    if($null -ne $wfp){
      try{
        $script:wfpCleanupStage='lease';Assert-WfpAlive
        $script:wfpCleanupStage='stop-command'
        $wfp.StandardInput.WriteLine('STOP');$wfp.StandardInput.Close()
        $script:wfpCleanupStage='wait-exit'
        Need ($wfp.WaitForExit(10000)) 'wfp stop timeout'
        $script:wfpCleanupStage='output'
        Need ($wfpOut.Wait(3000) -and $wfpErr.Wait(3000)) 'wfp cleanup output'
        $script:wfpCleanupStage='proof'
        Need ($wfp.ExitCode -eq 0 -and $wfpOut.Result.Trim() -ceq 'WFP_CLEANED count=4' -and $wfpErr.Result.Length -eq 0) 'wfp cleanup proof'
      }catch{
        $clean=$false;Write-Output ('CLEANUP_WITNESS_FAILED phase=wfp-'+$wfpCleanupStage)
        try{if(-not $wfp.HasExited){$wfp.Kill();[void]$wfp.WaitForExit(5000)}}catch{}
      }finally{$wfp.Dispose()}
    }
    if($clean){foreach($n in $ruleNames){try {
      if(Get-NetFirewallRule -Name $n -ErrorAction SilentlyContinue){Remove-NetFirewallRule -Name $n -ErrorAction Stop}
      Need (-not (Get-NetFirewallRule -Name $n -ErrorAction SilentlyContinue)) 'rule cleanup'
    }catch{$clean=$false}}}
    try {if($base -and (Test-Path -LiteralPath $base)){Remove-Item -LiteralPath $base -Recurse -Force;Need (-not (Test-Path -LiteralPath $base)) 'fixture cleanup'}}catch{$clean=$false}
    if(-not $clean){Write-Output 'ISOLATION_PREFLIGHT_FAILED stage=cleanup'}
}
Need ($ok -and $clean) 'synthetic isolation preflight incomplete'
# Do not call this a WebView2 test or general egress proof. The local canary may be bypassed
# by Windows loopback semantics, and broker traffic is not exercised.
Write-Output 'SYNTHETIC_PREFLIGHT_PASS account_desktop_acl_local_tcp_ipv4_ipv6=true wfp_dynamic_fixture=true cleanup=true webview2=false broker_containment=false release_gate=red'
