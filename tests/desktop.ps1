# Windows desktop integration check for the production executable. All control
# IDs come from src/model.rs. The parent may be hidden, so inspect WS_VISIBLE
# on each child rather than the visibility of its ancestors.
param([string]$Executable = (Join-Path $PSScriptRoot '..\bin\AsmCalculator.exe'))

$ErrorActionPreference = 'Stop'
$path = (Get-Item -LiteralPath $Executable -ErrorAction Stop).FullName
if (-not ('AsmDesktop.Window' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;

namespace AsmDesktop {
    public sealed class Window {
        delegate bool Visitor(IntPtr hwnd, IntPtr unused);
        [DllImport("user32.dll")] static extern bool EnumThreadWindows(int tid, Visitor callback, IntPtr unused);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
        [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h, int id);
        [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h, int index);
        [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
        [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, int msg, IntPtr wp, IntPtr lp);
        [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
        [DllImport("user32.dll")] public static extern int GetGuiResources(IntPtr process, uint kind);
        [DllImport("user32.dll", CharSet=CharSet.Unicode)]
        static extern int GetClassName(IntPtr h, StringBuilder name, int size);
        [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW", ExactSpelling=true, CharSet=CharSet.Unicode)]
        static extern IntPtr Send(IntPtr h, int msg, IntPtr wp, IntPtr lp, int flags, int timeout, out IntPtr result);
        [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW", ExactSpelling=true, CharSet=CharSet.Unicode)]
        static extern IntPtr SetText(IntPtr h, int msg, IntPtr wp, string text, int flags, int timeout, out IntPtr result);
        [DllImport("user32.dll", EntryPoint="SendMessageTimeoutW", ExactSpelling=true, CharSet=CharSet.Unicode)]
        static extern IntPtr GetText(IntPtr h, int msg, IntPtr wp, StringBuilder text, int flags, int timeout, out IntPtr result);

        readonly Process app;
        IntPtr root;
        public Window(Process process) { app = process; }
        bool Owned(IntPtr h) {
            int pid;
            return h != IntPtr.Zero && !app.HasExited &&
                GetWindowThreadProcessId(h, out pid) != 0 && pid == app.Id;
        }
        public bool Find() {
            app.Refresh();
            if (app.HasExited) throw new Exception("The test process exited during startup.");
            foreach (ProcessThread t in app.Threads) {
                EnumThreadWindows(t.Id, delegate(IntPtr h, IntPtr unused) {
                    if (Owned(h) && GetDlgItem(h,1)!=IntPtr.Zero && GetDlgItem(h,2)!=IntPtr.Zero) {
                        root = h;
                        return false;
                    }
                    return true;
                }, IntPtr.Zero);
                if (Owned(root)) {
                    ShowWindow(root, 0); // SW_HIDE, including apps that set a second show state
                    return true;
                }
            }
            return false;
        }
        public void Close() {
            if (Owned(root)) PostMessageW(root,0x0010,IntPtr.Zero,IntPtr.Zero); // WM_CLOSE
        }
        IntPtr Child(int id, string expected) {
            if (!Owned(root)) throw new Exception("Test window unavailable.");
            IntPtr h = GetDlgItem(root, id);
            if (!Owned(h)) throw new Exception("Control unavailable: " + id);
            if (expected!=null) {
                var name = new StringBuilder(64);
                GetClassName(h,name,name.Capacity);
                if (!String.Equals(name.ToString(), expected, StringComparison.OrdinalIgnoreCase))
                    throw new Exception("Control " + id + " has class " + name + ", expected " + expected);
                if ((GetWindowLongW(h,-16) & 0x10000000)==0 || !IsWindowEnabled(h))
                    throw new Exception("Control is hidden or disabled: " + id);
            }
            return h;
        }
        static IntPtr Message(IntPtr h, int code, int wp, IntPtr lp) {
            IntPtr answer;
            if (Send(h,code,(IntPtr)wp,lp,3,3000,out answer)==IntPtr.Zero)
                throw new Exception("Control message timed out or failed: " + code);
            return answer;
        }
        public string Read(int id) {
            var s = new StringBuilder(2048);
            IntPtr result;
            if (GetText(Child(id,null),0x000D,(IntPtr)s.Capacity,s,3,3000,out result)==IntPtr.Zero)
                throw new Exception("WM_GETTEXT failed: " + id);
            return s.ToString();
        }
        public bool Enabled(int id) { return IsWindowEnabled(Child(id,null)); }
        public void Edit(int id, string text) {
            IntPtr result;
            if (SetText(Child(id,"Edit"),0x000C,IntPtr.Zero,text,3,3000,out result)==IntPtr.Zero ||
                result==IntPtr.Zero) throw new Exception("WM_SETTEXT failed: " + id);
        }
        public void Click(int id) {
            // Deliberately exclude copy commands and result labels, Help and Pin.
            if (!((id>=1 && id<=8) || id==10 || (id>=12 && id<=15) ||
                (id>=19 && id<=23) || (id>=25 && id<=28) || (id>=30 && id<=33) ||
                (id>=45 && id<=47) || (id>=70 && id<=113) || (id>=120 && id<=199)))
                throw new Exception("Unexpected click target: " + id);
            Message(Child(id,"Button"),0x00F5,0,IntPtr.Zero); // BM_CLICK
        }
        public void Select(int id, int index) {
            IntPtr control = Child(id,"ComboBox");
            if (Message(control,0x014E,index,IntPtr.Zero).ToInt64()!=index)
                throw new Exception("CB_SETCURSEL failed: " + id);
            Message(root,0x0111,id | (1<<16),control); // WM_COMMAND, CBN_SELCHANGE
        }
    }
}
'@
}

function Invoke-DesktopButton([int]$Id) {
    $window.Click($Id)
    Start-Sleep -Milliseconds 8
}
function Set-DesktopInput([int]$Id, [string]$Text) {
    $window.Edit($Id, $Text)
    Start-Sleep -Milliseconds 8
}
function Assert-DesktopField([int]$Id, [string]$Expected, [switch]$Pattern, [switch]$Compact) {
    # Allow for a posted refresh after EN_CHANGE and for delayed control creation.
    $deadline = [DateTime]::UtcNow.AddSeconds(2)
    do {
        $actual = $window.Read($Id).Trim()
        if ($Compact) { $actual = $actual -replace '\s+', '' }
        if (($Pattern -and $actual -cmatch $Expected) -or (!$Pattern -and $actual -ceq $Expected)) {
            $script:verified++
            return
        }
        Start-Sleep -Milliseconds 20
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "Control $Id expected '$Expected', got '$actual'."
}
function Assert-DesktopFlags([string]$Names, [string]$Values) {
    $tokens = $Names.Split(' ')
    for ($i=0; $i -lt $tokens.Length; $i++) {
        Assert-DesktopField (200+$i) ($tokens[$i]+$Values[$i]) -Compact
    }
}
function Select-DesktopInstruction([string]$Name) {
    foreach ($id in 70..113) {
        if ($window.Read($id).Trim() -ceq $Name) {
            Invoke-DesktopButton $id
            Assert-DesktopField 230 $Name
            return
        }
    }
    throw "Instruction '$Name' missing from the current palette."
}
function Get-DesktopCounts {
    $app.Refresh()
    [pscustomobject]@{
        GDI = [AsmDesktop.Window]::GetGuiResources($app.Handle,0)
        USER = [AsmDesktop.Window]::GetGuiResources($app.Handle,1)
        Handles = $app.HandleCount
    }
}

$script:verified = 0
$app = Start-Process -FilePath $path -WorkingDirectory (Split-Path -Path $path) -WindowStyle Hidden -PassThru
$window = [AsmDesktop.Window]::new($app)
try {
    $null = $app.WaitForInputIdle(8000)
    $wait = [DateTime]::UtcNow.AddSeconds(5)
    while (!$window.Find()) {
        if ([DateTime]::UtcNow -ge $wait) { throw "No calculator window in test process $($app.Id)." }
        Start-Sleep -Milliseconds 40
    }
    Start-Sleep -Milliseconds 80
    Assert-DesktopField 16 '7FFFFFFFFFFFFFFF'
    Assert-DesktopField 17 '1'
    Assert-DesktopField 230 'ADD'
    Assert-DesktopField 40 '8000 0000 0000 0000'
    Assert-DesktopField 41 '9223372036854775808'
    Assert-DesktopField 42 '-9223372036854775808'
    Assert-DesktopFlags 'CF PF AF ZF SF OF' '011011'
    Assert-DesktopField 220 '^\u2713\s+JO$' -Pattern
    Assert-DesktopField 221 '^\u00D7\s+JNO$' -Pattern
    Invoke-DesktopButton 7 # 32-bit
    Assert-DesktopField 40 '0000 0000'
    Assert-DesktopFlags 'CF PF AF ZF SF OF' '111100'
    Invoke-DesktopButton 8 # 64-bit
    Assert-DesktopField 16 '7FFFFFFFFFFFFFFF'
    Invoke-DesktopButton 13 # DEC
    Assert-DesktopField 16 '9223372036854775807'
    Invoke-DesktopButton 12 # HEX
    Set-DesktopInput 16 '63'
    Select-DesktopInstruction ADC
    Invoke-DesktopButton 25 # CF in
    Assert-DesktopField 40 '0000 0000 0000 0065'
    Invoke-DesktopButton 25
    Assert-DesktopField 40 '0000 0000 0000 0064'
    Assert-DesktopFlags 'CF PF AF ZF SF OF' '000000'
    Invoke-DesktopButton 7
    Set-DesktopInput 16 '10'
    Select-DesktopInstruction DAA
    Invoke-DesktopButton 26 # AF in
    Assert-DesktopField 40 '0000 0016'
    Invoke-DesktopButton 26
    Assert-DesktopField 40 '0000 0010'
    Set-DesktopInput 16 '1'
    Set-DesktopInput 17 '80000000'
    Select-DesktopInstruction SHLD
    Set-DesktopInput 18 '1'
    Assert-DesktopField 40 '0000 0003'
    Set-DesktopInput 18 '4'
    Assert-DesktopField 40 '0000 0018'
    Select-DesktopInstruction DIV
    Set-DesktopInput 17 '0'
    Assert-DesktopField 233 'zero' -Pattern
    if ($window.Enabled(23)) { throw 'Division by zero left the result transfer enabled.' }
    Set-DesktopInput 16 'G'
    Assert-DesktopField 233 'value for A' -Pattern
    Invoke-DesktopButton 15 # Clear
    Select-DesktopInstruction SUB
    Invoke-DesktopButton 8
    Set-DesktopInput 16 '7FFFFFFFFFFFFFFF'
    Set-DesktopInput 17 '1'
    Invoke-DesktopButton 4 # ARM
    Assert-DesktopField 230 'ADDS'
    Assert-DesktopFlags 'N Z C V' '1001'
    Assert-DesktopField 216 '^\u2713\s+B\.VS$' -Pattern
    Select-DesktopInstruction CSEL
    Assert-DesktopField 40 '0000 0000 0000 0001'
    Invoke-DesktopButton 31 # Z input, EQ succeeds
    Assert-DesktopField 40 '7FFF FFFF FFFF FFFF'
    $window.Select(29,1) # NE
    Assert-DesktopField 40 '0000 0000 0000 0001'
    foreach ($flag in 30,32,33) { Invoke-DesktopButton $flag }
    Assert-DesktopFlags 'N Z C V' '1111'
    Assert-DesktopField 231 'Unchanged'
    Invoke-DesktopButton 15
    Set-DesktopInput 16 '1'
    Set-DesktopInput 17 '20'
    Select-DesktopInstruction LSL
    Assert-DesktopField 40 '0000 0001 0000 0000'
    Invoke-DesktopButton 7 # A64 W32
    Assert-DesktopField 40 '0000 0001'
    Invoke-DesktopButton 27 # A32
    Assert-DesktopField 40 '0000 0000'
    Select-DesktopInstruction LSLS
    Assert-DesktopFlags 'N Z C V' '0110'
    Assert-DesktopField 231 'Writes NZC'
    Invoke-DesktopButton 28 # A64, fall back from LSLS
    Assert-DesktopField 230 'ADDS'
    Invoke-DesktopButton 3 # x86 restores SUB
    Assert-DesktopField 230 'SUB'
    Set-DesktopInput 16 '41424344'
    Set-DesktopInput 17 '0'
    Invoke-DesktopButton 23 # Convert result
    Assert-DesktopField 50 '41424344'
    Assert-DesktopField 53 '01000001010000100100001101000100' -Compact
    Assert-DesktopField 56 '44 43 42 41'
    Assert-DesktopField 57 'DCBA'
    Invoke-DesktopButton 6 # BE
    Assert-DesktopField 57 'ABCD'
    Invoke-DesktopButton 125 # bit 5
    Assert-DesktopField 50 '41424364'
    Assert-DesktopField 57 'ABCd'
    Invoke-DesktopButton 45
    Assert-DesktopField 16 '41424364'
    Invoke-DesktopButton 19 # Open operand A
    Invoke-DesktopButton 196 # BSWAP
    Assert-DesktopField 50 '64434241'
    Invoke-DesktopButton 5 # LE
    Assert-DesktopField 57 'ABCd'
    # Test tie rounding in the shipped executable, including CRT initialization.
    Set-DesktopInput 50 '3F804000'
    Assert-DesktopField 55 '1.00195312'
    Set-DesktopInput 50 'BF804000'
    Assert-DesktopField 55 '-1.00195312'
    Set-DesktopInput 55 '1.000000059604644775390625'
    Assert-DesktopField 50 '3F800000'
    Set-DesktopInput 55 '1.0000000596046447753906251'
    Assert-DesktopField 50 '3F800001'
    Set-DesktopInput 55 '-1.5'
    Assert-DesktopField 50 'BFC00000'
    $window.Select(48,34) # custom base 36
    Set-DesktopInput 54 '10'
    Assert-DesktopField 51 '36'
    Set-DesktopInput 50 '100000000'
    if ($window.Enabled(45) -or $window.Enabled(46)) { throw 'Invalid converter input allowed transfer.' }
    Assert-DesktopField 231 'Esc to restore' -Pattern
    Set-DesktopInput 50 '0'
    Invoke-DesktopButton 8
    Set-DesktopInput 50 '3FF0000800000000'
    Assert-DesktopField 55 '1.0000076293945312'
    Set-DesktopInput 50 'BFF0000800000000'
    Assert-DesktopField 55 '-1.0000076293945312'
    Set-DesktopInput 55 '1.00000000000000011102230246251565404236316680908203125'
    Assert-DesktopField 50 '3FF0000000000000'
    Set-DesktopInput 55 '1.000000000000000111022302462515654042363166809082031251'
    Assert-DesktopField 50 '3FF0000000000001'
    Set-DesktopInput 50 '0'
    Invoke-DesktopButton 183 # bit 63
    Assert-DesktopField 50 '8000000000000000'
    Assert-DesktopField 52 '-9223372036854775808'
    Invoke-DesktopButton 120 # bit 0
    Assert-DesktopField 50 '8000000000000001'
    Invoke-DesktopButton 46
    Assert-DesktopField 17 '8000000000000001'

    # Warm each tab and theme before comparing like-for-like GUI object counts.
    foreach ($cycle in 1..23) {
        foreach ($id in 2,4,1,10,2,3,1,10) { Invoke-DesktopButton $id }
        if ($cycle -eq 3) { $baseline = Get-DesktopCounts }
    }
    Assert-DesktopField 230 'SUB'
    Assert-DesktopField 17 '8000000000000001'
    $after = Get-DesktopCounts
    Write-Output "20 warm cycles. Before $baseline, after $after."
    if ($after.GDI -gt $baseline.GDI+5 -or $after.USER -gt $baseline.USER+5) {
        throw 'Repeated tab and theme changes increased the GUI object count.'
    }
    Write-Output "$script:verified native desktop checks passed."
} finally {
    try {
        if (!$app.HasExited) {
            $window.Close()
            if (!$app.WaitForExit(5000)) {
                # Only the Process object started here may be stopped after a timeout.
                $app.Kill()
                throw 'Test process did not respond to WM_CLOSE.'
            }
        }
        if ($app.ExitCode -ne 0) { throw "Test process exited with code $($app.ExitCode)." }
    } finally { $app.Dispose() }
}
