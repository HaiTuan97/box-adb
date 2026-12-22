//! Zero-fork shell hooks (`box-adb init zsh|bash|powershell`).

const POSIX_MODE_ROUTE: &str = r#"
_box_adb_is_mode_switch() {
  local arg device=0 skip=0
  for arg in "$@"; do
    if (( skip )); then
      skip=0
      continue
    fi
    case "$arg" in
      -s|--serial|--transport) skip=1 ;;
      -s?*|--serial=*|--transport=*|--direct-usb) ;;
      device) (( device )) && return 1; device=1 ;;
      tcpip|usb) return "$((1 - device))" ;;
      *) return 1 ;;
    esac
  done
  return 1
}
"#;

pub fn init_script(shell: &str) -> Result<String, String> {
    let info_unix = "~/.config/box-adb/daemon.info";
    let script = match shell {
        "zsh" => Ok(format!(
            r#"# box-adb zero-fork zsh integration — add `eval "$(box-adb init zsh)"` to ~/.zshrc
zmodload zsh/net/tcp 2>/dev/null || true
typeset -g _BOX_ADB_FD=""
typeset -g _BOX_ADB_TOKEN=""
typeset -g _BOX_ADB_PORT=""

_box_adb_connect() {{
  local info_file="{info_unix}"
  info_file="${{info_file/#\~/$HOME}}"
  if [[ ! -f "$info_file" ]]; then
    command box-adb daemon start >/dev/null 2>&1 || return 1
  fi
  local port tok pid
  read -r port tok pid < "$info_file" 2>/dev/null || return 1
  if [[ -n "$_BOX_ADB_FD" && "$_BOX_ADB_PORT" == "$port" && "$_BOX_ADB_TOKEN" == "$tok" ]]; then
    return 0
  fi
  [[ -n "$_BOX_ADB_FD" ]] && ztcp -c "$_BOX_ADB_FD" 2>/dev/null
  _BOX_ADB_FD=""
  if ! ztcp 127.0.0.1 "$port" 2>/dev/null; then
    command box-adb daemon start >/dev/null 2>&1 || return 1
    read -r port tok pid < "$info_file" 2>/dev/null || return 1
    ztcp 127.0.0.1 "$port" 2>/dev/null || return 1
  fi
  _BOX_ADB_FD="$REPLY"
  _BOX_ADB_PORT="$port"
  _BOX_ADB_TOKEN="$tok"
  return 0
}}

box-adb() {{
  # Route fast device commands + --box-version through zero-fork TCP to `box-adb daemon`.
  local fast=0
  if [[ "$1" == "device" || "$1" == "--box-version" ]]; then
    fast=1
  elif [[ ( "$1" == "-s" || "$1" == "--serial" ) && "$3" == "device" ]]; then
    fast=1
  elif [[ "$1" == --serial=* && "$2" == "device" ]]; then
    fast=1
  fi
  if (( ! fast )) || _box_adb_is_mode_switch "$@"; then
    command box-adb "$@"
    return $?
  fi
  if ! _box_adb_connect; then
    command box-adb "$@"
    return $?
  fi
  local payload="${{_BOX_ADB_TOKEN}}	${{PWD}}"
  local arg
  for arg in "$@"; do
    arg="${{arg//\\/\\\\}}"
    arg="${{arg//$'\t'/\\t}}"
    arg="${{arg//$'\n'/\\n}}"
    payload+="	${{arg}}"
  done
  if ! print -r -u "$_BOX_ADB_FD" -- "$payload" 2>/dev/null; then
    ztcp -c "$_BOX_ADB_FD" 2>/dev/null
    _BOX_ADB_FD=""
    command box-adb "$@"
    return $?
  fi
  local line code=0
  while IFS= read -r -u "$_BOX_ADB_FD" line; do
    case "$line" in
      O:*) printf '%b\n' "${{line#O:}}" ;;
      E:*) printf '%b\n' "${{line#E:}}" >&2 ;;
      X:*) code="${{line#X:}}"; break ;;
    esac
  done
  return "$code"
}}
"#
        )),
        "bash" => Ok(r#"# box-adb zero-fork bash integration — add `eval "$(box-adb init bash)"` to ~/.bashrc
_BOX_ADB_TOKEN=""
_BOX_ADB_PORT=""
_BOX_ADB_OPEN=0

_box_adb_connect() {
  local info_file="$HOME/.config/box-adb/daemon.info"
  if [[ ! -f "$info_file" ]]; then
    command box-adb daemon start >/dev/null 2>&1 || return 1
  fi
  local port tok pid
  read -r port tok pid < "$info_file" 2>/dev/null || return 1
  if [[ "$_BOX_ADB_OPEN" -eq 1 && "$_BOX_ADB_PORT" == "$port" && "$_BOX_ADB_TOKEN" == "$tok" ]]; then
    return 0
  fi
  exec 9>&- 9<&- 2>/dev/null || true
  _BOX_ADB_OPEN=0
  if ! exec 9<>"/dev/tcp/127.0.0.1/$port" 2>/dev/null; then
    command box-adb daemon start >/dev/null 2>&1 || return 1
    read -r port tok pid < "$info_file" 2>/dev/null || return 1
    exec 9<>"/dev/tcp/127.0.0.1/$port" 2>/dev/null || return 1
  fi
  _BOX_ADB_PORT="$port"
  _BOX_ADB_TOKEN="$tok"
  _BOX_ADB_OPEN=1
  return 0
}

box-adb() {
  local fast=0
  if [[ "$1" == "device" || "$1" == "--box-version" ]]; then
    fast=1
  elif [[ ( "$1" == "-s" || "$1" == "--serial" ) && "$3" == "device" ]]; then
    fast=1
  elif [[ "$1" == --serial=* && "$2" == "device" ]]; then
    fast=1
  fi
  if [[ "$fast" -eq 0 ]] || _box_adb_is_mode_switch "$@"; then
    command box-adb "$@"
    return $?
  fi
  if ! _box_adb_connect; then
    command box-adb "$@"
    return $?
  fi
  local payload="${_BOX_ADB_TOKEN}	${PWD}"
  local arg
  for arg in "$@"; do
    arg="${arg//\\/\\\\}"
    arg="${arg//$'\t'/\\t}"
    arg="${arg//$'\n'/\\n}"
    payload+="	${arg}"
  done
  if ! printf '%s\n' "$payload" >&9 2>/dev/null; then
    exec 9>&- 9<&- 2>/dev/null || true
    _BOX_ADB_OPEN=0
    command box-adb "$@"
    return $?
  fi
  local line code=0
  while IFS= read -r -u 9 line; do
    case "$line" in
      O:*) printf '%b\n' "${line#O:}" ;;
      E:*) printf '%b\n' "${line#E:}" >&2 ;;
      X:*) code="${line#X:}"; break ;;
    esac
  done
  return "$code"
}
"#
            .to_owned()),
        "powershell" | "pwsh" => Ok(
            r#"# box-adb zero-fork PowerShell integration — add `box-adb init powershell | Invoke-Expression` to $PROFILE
$script:BoxAdbClient = $null
$script:BoxAdbReader = $null
$script:BoxAdbWriter = $null
$script:BoxAdbToken  = ""
$script:BoxAdbPort   = 0

function script:Connect-BoxAdbDaemon {
    $infoPath = Join-Path $env:USERPROFILE ".config\box-adb\daemon.info"
    if (-not (Test-Path $infoPath)) {
        & (Get-Command box-adb.exe -CommandType Application | Select-Object -First 1) daemon start *> $null
        if (-not (Test-Path $infoPath)) { return $false }
    }
    $parts = (Get-Content -Raw $infoPath).Trim() -split '\s+'
    if ($parts.Length -lt 2) { return $false }
    $port = [int]$parts[0]
    $tok  = $parts[1]
    if ($script:BoxAdbClient -and $script:BoxAdbClient.Connected -and $script:BoxAdbPort -eq $port -and $script:BoxAdbToken -eq $tok) {
        return $true
    }
    try {
        if ($script:BoxAdbClient) { $script:BoxAdbClient.Dispose() }
        $client = [System.Net.Sockets.TcpClient]::new("127.0.0.1", $port)
        $client.NoDelay = $true
        $stream = $client.GetStream()
        $script:BoxAdbClient = $client
        $script:BoxAdbReader = [System.IO.StreamReader]::new($stream, [System.Text.Encoding]::UTF8)
        $script:BoxAdbWriter = [System.IO.StreamWriter]::new($stream, [System.Text.UTF8Encoding]::new($false))
        $script:BoxAdbWriter.AutoFlush = $true
        $script:BoxAdbPort = $port
        $script:BoxAdbToken = $tok
        return $true
    } catch {
        return $false
    }
}

function script:Test-BoxAdbModeSwitch {
    param([string[]]$CommandArgs)
    $device = $false
    $skip = $false
    foreach ($arg in $CommandArgs) {
        if ($skip) { $skip = $false; continue }
        if ($arg -cin @("-s", "--serial", "--transport")) { $skip = $true; continue }
        if ($arg -ceq "--direct-usb" -or $arg -clike "-s?*" -or
            $arg -clike "--serial=*" -or $arg -clike "--transport=*") { continue }
        if ($arg -ceq "device" -and -not $device) { $device = $true; continue }
        return ($device -and ($arg -cin @("tcpip", "usb")))
    }
    return $false
}

function global:box-adb {
    param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Args)
    $fast = $false
    if ($Args.Length -ge 1 -and ($Args[0] -eq "device" -or $Args[0] -eq "--box-version")) { $fast = $true }
    elseif ($Args.Length -ge 3 -and ($Args[0] -eq "-s" -or $Args[0] -eq "--serial") -and $Args[2] -eq "device") { $fast = $true }
    elseif ($Args.Length -ge 2 -and $Args[0].StartsWith("--serial=") -and $Args[1] -eq "device") { $fast = $true }

    if (-not $fast -or (Test-BoxAdbModeSwitch -CommandArgs $Args) -or -not (Connect-BoxAdbDaemon)) {
        $exe = (Get-Command box-adb.exe -CommandType Application | Select-Object -First 1)
        & $exe @Args
        return
    }
    $escaped = @($script:BoxAdbToken, (Get-Location).Path) + ($Args | ForEach-Object {
        $_.Replace('\', '\\').Replace("`t", '\t').Replace("`n", '\n')
    })
    try {
        $script:BoxAdbWriter.WriteLine(($escaped -join "`t"))
        while ($null -ne ($line = $script:BoxAdbReader.ReadLine())) {
            if ($line.StartsWith("O:")) { Write-Output ($line.Substring(2).Replace('\t', "`t").Replace('\n', "`n").Replace('\\', '\')) }
            elseif ($line.StartsWith("E:")) { [Console]::Error.WriteLine($line.Substring(2).Replace('\t', "`t").Replace('\n', "`n").Replace('\\', '\')) }
            elseif ($line.StartsWith("X:")) { $global:LASTEXITCODE = [int]$line.Substring(2); break }
        }
    } catch {
        if ($script:BoxAdbClient) { $script:BoxAdbClient.Dispose(); $script:BoxAdbClient = $null }
        $exe = (Get-Command box-adb.exe -CommandType Application | Select-Object -First 1)
        & $exe @Args
    }
}
"#
            .to_owned(),
        ),
        _ => Err(format!(
            "unsupported shell {shell:?}; expected one of: zsh, bash, powershell"
        )),
    }?;
    if matches!(shell, "zsh" | "bash") {
        Ok(script + POSIX_MODE_ROUTE)
    } else {
        Ok(script)
    }
}
