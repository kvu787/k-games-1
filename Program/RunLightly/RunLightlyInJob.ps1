#Requires -Version 7

# Runs the command that RunLightly.ps1 gives it in a job object, whose limits hold
# every process that the command starts.
#
# Microsoft's documentation says that a job's processes start theirs in it, but
# what PowerShell or another .NET process starts here is sometimes in no job. So
# the command's process is made suspended and put in the job before it runs, and
# WatchJob adopts the others.

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($args.Count -ne 1) {
    Write-Error 'Run RunLightly.ps1, which runs this.'
}
$gzip = [System.IO.Compression.GZipStream]::new([System.IO.MemoryStream]::new([Convert]::FromBase64String($args[0])), [System.IO.Compression.CompressionMode]::Decompress)
$given = @([System.Management.Automation.PSSerializer]::Deserialize([System.IO.StreamReader]::new($gzip).ReadToEnd()))
$command = [string]$given[0]
$arguments = @($given | Select-Object -Skip 1)

$found = Get-Command $command -ErrorAction SilentlyContinue | Select-Object -First 1
$program = if ($found -and $found.CommandType -eq 'Application') { $found.Source }

# The words that a program gets, as PowerShell passes them when it runs one
# itself: a list is one word, its items with commas between them.
function Get-Word($argument) {
    $items = [System.Management.Automation.LanguagePrimitives]::GetEnumerable($argument)
    if ($null -ne $items) {
        (@($items) | ForEach-Object { Get-Word $_ }) -join ','
    } else {
        "$argument"
    }
}
# PowerShell gives a script an argument written as -name:value as two.
$words = @(for ($index = 0; $index -lt $arguments.Count; $index++) {
    $argument = $arguments[$index]
    if ($null -eq $argument) {
        continue
    }
    if ($argument -is [psobject] -and $argument.PSObject.Properties['<CommandParameterName>'] -and "$argument".EndsWith(':') -and $index + 1 -lt $arguments.Count) {
        $index++
        "$argument" + (Get-Word $arguments[$index])
    } else {
        Get-Word $argument
    }
})

if ($env:KGAMES_LIGHT_JOB) {
    $global:LASTEXITCODE = 0
    if ($program) {
        & $program @words
    } else {
        # The arguments keep PowerShell's marks on the ones written as parameters.
        & {
            Set-StrictMode -Off
            $ErrorActionPreference = 'Continue'
            & $command @arguments
        }
    }
    exit $LASTEXITCODE
}

$percent = 33
if ($env:KGAMES_LIGHT_CPU_PERCENT) {
    $percent = [int]$env:KGAMES_LIGHT_CPU_PERCENT
}

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Lightly {
    [StructLayout(LayoutKind.Sequential)]
    struct ExtendedLimits {
        public long PerProcessUserTimeLimit, PerJobUserTimeLimit;
        public uint LimitFlags;
        public UIntPtr MinimumWorkingSetSize, MaximumWorkingSetSize;
        public uint ActiveProcessLimit;
        public UIntPtr Affinity;
        public uint PriorityClass, SchedulingClass;
        public ulong ReadOperationCount, WriteOperationCount, OtherOperationCount, ReadTransferCount, WriteTransferCount, OtherTransferCount;
        public UIntPtr ProcessMemoryLimit, JobMemoryLimit, PeakProcessMemoryUsed, PeakJobMemoryUsed;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct CpuRateControl {
        public uint ControlFlags, CpuRate;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct MemoryPriority {
        public uint Priority;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct PowerThrottling {
        public uint Version, ControlMask, StateMask;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct StartupInfo {
        public int cb;
        public IntPtr lpReserved, lpDesktop, lpTitle;
        public int dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
        public short wShowWindow, cbReserved2;
        public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct ProcessInformation {
        public IntPtr hProcess, hThread;
        public int dwProcessId, dwThreadId;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct ProcessEntry {
        public uint dwSize, cntUsage, th32ProcessID;
        public UIntPtr th32DefaultHeapID;
        public uint th32ModuleID, cntThreads, th32ParentProcessID;
        public int pcPriClassBase;
        public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)]
        public string szExeFile;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetSystemCpuSetInformation(IntPtr information, uint length, out uint returned, IntPtr process, uint flags);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr CreateJobObjectW(IntPtr attributes, string name);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool SetInformationJobObject(IntPtr job, int informationClass, ref ExtendedLimits information, int length);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool SetInformationJobObject(IntPtr job, int informationClass, ref CpuRateControl information, int length);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool QueryInformationJobObject(IntPtr job, int informationClass, IntPtr information, int length, out int returned);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool SetProcessInformation(IntPtr process, int informationClass, ref MemoryPriority information, int length);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool SetProcessInformation(IntPtr process, int informationClass, ref PowerThrottling information, int length);
    // Undocumented, but the only way to lower I/O priority to Low.
    // PROCESS_MODE_BACKGROUND_BEGIN sets Very Low, which other I/O can starve.
    [DllImport("ntdll.dll")]
    static extern int NtSetInformationProcess(IntPtr process, int informationClass, ref int information, int length);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern IntPtr OpenProcess(uint access, bool inherit, uint processId);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool IsProcessInJob(IntPtr process, IntPtr job, out bool inJob);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint processId);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool Process32FirstW(IntPtr snapshot, ref ProcessEntry entry);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool Process32NextW(IntPtr snapshot, ref ProcessEntry entry);
    // CreateProcessW may write to the command line, so it isn't a string.
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool CreateProcessW(string application, [In, Out] char[] commandLine, IntPtr processAttributes, IntPtr threadAttributes, bool inheritHandles, uint flags, IntPtr environment, string directory, ref StartupInfo startupInfo, out ProcessInformation information);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern uint ResumeThread(IntPtr thread);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern uint WaitForSingleObject(IntPtr handle, uint milliseconds);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetExitCodeProcess(IntPtr process, out int exitCode);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool TerminateProcess(IntPtr process, uint exitCode);
    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll")]
    static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetProcessTimes(IntPtr process, out long creation, out long exit, out long kernel, out long user);

    const int JobObjectBasicProcessIdList = 3;
    const int ERROR_MORE_DATA = 234;
    const int CpuSetInformation = 0;
    const int JobObjectExtendedLimitInformation = 9;
    const int JobObjectCpuRateControlInformation = 15;
    const uint JOB_OBJECT_LIMIT_AFFINITY = 0x10;
    const uint JOB_OBJECT_LIMIT_PRIORITY_CLASS = 0x20;
    const uint JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE = 0x2000;
    const uint IDLE_PRIORITY_CLASS = 0x40;
    const uint JOB_OBJECT_CPU_RATE_CONTROL_ENABLE = 0x1;
    const uint JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP = 0x4;
    const int ProcessMemoryPriority = 0;
    const int ProcessPowerThrottling = 4;
    const uint MEMORY_PRIORITY_LOW = 2;
    const uint PROCESS_POWER_THROTTLING_CURRENT_VERSION = 1;
    const uint PROCESS_POWER_THROTTLING_EXECUTION_SPEED = 0x1;
    const int ProcessIoPriority = 33;
    const int IoPriorityLow = 1;
    const uint PROCESS_TERMINATE = 0x1;
    const uint PROCESS_SET_QUOTA = 0x100;
    const uint PROCESS_SET_INFORMATION = 0x200;
    const uint PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
    const uint CREATE_SUSPENDED = 0x4;
    const uint INFINITE = 0xFFFFFFFF;
    const uint TH32CS_SNAPPROCESS = 0x2;
    static readonly IntPtr INVALID_HANDLE_VALUE = new IntPtr(-1);

    public static int ProcessorCount;

    static IntPtr job;

    // The efficiency cores as an affinity mask, or all but a quarter of the cores if
    // they're all alike.
    public static ulong EfficientProcessors() {
        uint length;
        GetSystemCpuSetInformation(IntPtr.Zero, 0, out length, IntPtr.Zero, 0);
        IntPtr buffer = Marshal.AllocHGlobal((int)length);
        try {
            if (!GetSystemCpuSetInformation(buffer, length, out length, IntPtr.Zero, 0)) {
                throw new System.ComponentModel.Win32Exception();
            }
            // SYSTEM_CPU_SET_INFORMATION. Only group 0, as a job's affinity is one group's.
            var processors = new System.Collections.Generic.List<(int Logical, int Efficiency)>();
            for (int offset = 0; offset < length;) {
                int size = Marshal.ReadInt32(buffer, offset);
                int type = Marshal.ReadInt32(buffer, offset + 4);
                ushort group = (ushort)Marshal.ReadInt16(buffer, offset + 12);
                if (type == CpuSetInformation && group == 0) {
                    processors.Add((Marshal.ReadByte(buffer, offset + 14), Marshal.ReadByte(buffer, offset + 18)));
                }
                offset += size;
            }
            ProcessorCount = processors.Count;
            int least = int.MaxValue, most = int.MinValue;
            foreach (var processor in processors) {
                least = Math.Min(least, processor.Efficiency);
                most = Math.Max(most, processor.Efficiency);
            }
            ulong mask = 0;
            if (least != most) {
                foreach (var processor in processors) {
                    if (processor.Efficiency == least) {
                        mask |= 1UL << processor.Logical;
                    }
                }
            } else {
                processors.Sort();
                int count = Math.Max(1, processors.Count - processors.Count / 4);
                for (int index = 0; index < count; index++) {
                    mask |= 1UL << processors[index].Logical;
                }
            }
            return mask;
        } finally {
            Marshal.FreeHGlobal(buffer);
        }
    }

    // The job ends its processes when its last handle closes. A process that must
    // outlive this one opens a handle of its own by the name.
    public static void Confine(string name, ulong processors, int percent) {
        job = CreateJobObjectW(IntPtr.Zero, name);
        if (job == IntPtr.Zero) {
            throw new System.ComponentModel.Win32Exception();
        }
        var limits = new ExtendedLimits {
            LimitFlags = JOB_OBJECT_LIMIT_AFFINITY | JOB_OBJECT_LIMIT_PRIORITY_CLASS | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            Affinity = new UIntPtr(processors),
            PriorityClass = IDLE_PRIORITY_CLASS,
        };
        if (!SetInformationJobObject(job, JobObjectExtendedLimitInformation, ref limits, Marshal.SizeOf<ExtendedLimits>())) {
            throw new System.ComponentModel.Win32Exception();
        }
        var rate = new CpuRateControl {
            ControlFlags = JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
            CpuRate = (uint)(Math.Clamp(percent, 1, 100) * 100),
        };
        if (!SetInformationJobObject(job, JobObjectCpuRateControlInformation, ref rate, Marshal.SizeOf<CpuRateControl>())) {
            throw new System.ComponentModel.Win32Exception();
        }
        if (!AssignProcessToJobObject(job, GetCurrentProcess())) {
            throw new System.ComponentModel.Win32Exception();
        }
    }

    // The processes that this one starts inherit both.
    public static void LowerIoAndMemoryPriority() {
        int io = IoPriorityLow;
        int status = NtSetInformationProcess(GetCurrentProcess(), ProcessIoPriority, ref io, sizeof(int));
        if (status != 0) {
            throw new InvalidOperationException("NtSetInformationProcess(ProcessIoPriority) failed with status 0x" + status.ToString("x"));
        }
        var memory = new MemoryPriority { Priority = MEMORY_PRIORITY_LOW };
        if (!SetProcessInformation(GetCurrentProcess(), ProcessMemoryPriority, ref memory, Marshal.SizeOf<MemoryPriority>())) {
            throw new System.ComponentModel.Win32Exception();
        }
    }

    // Processes don't inherit efficiency mode, so a thread keeps setting it.
    public static void WatchJob() {
        AdoptAndThrottle();
        var thread = new Thread(() => {
            while (true) {
                Thread.Sleep(250);
                AdoptAndThrottle();
            }
        }) { IsBackground = true, Name = "RunLightly job watch" };
        thread.Start();
    }

    static System.Collections.Generic.HashSet<uint> Members() {
        var members = new System.Collections.Generic.HashSet<uint>();
        int length = 64 * 1024;
        IntPtr buffer = Marshal.AllocHGlobal(length);
        try {
            int returned;
            // It fails if there are more processes than fit, and lists the ones that fit.
            if (!QueryInformationJobObject(job, JobObjectBasicProcessIdList, buffer, length, out returned)
                && Marshal.GetLastPInvokeError() != ERROR_MORE_DATA) {
                return members;
            }
            int count = Math.Min(Marshal.ReadInt32(buffer, 4), (length - 8) / IntPtr.Size);
            for (int index = 0; index < count; index++) {
                members.Add((uint)Marshal.ReadIntPtr(buffer, 8 + index * IntPtr.Size).ToInt64());
            }
        } finally {
            Marshal.FreeHGlobal(buffer);
        }
        return members;
    }

    static void AdoptAndThrottle() {
        var members = Members();
        IntPtr snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if (snapshot != INVALID_HANDLE_VALUE) {
            var entry = new ProcessEntry { dwSize = (uint)Marshal.SizeOf<ProcessEntry>() };
            for (bool more = Process32FirstW(snapshot, ref entry); more; more = Process32NextW(snapshot, ref entry)) {
                if (members.Contains(entry.th32ProcessID) || !members.Contains(entry.th32ParentProcessID)) {
                    continue;
                }
                // csrss starts it, and it isn't the process's work.
                if (string.Equals(entry.szExeFile, "conhost.exe", StringComparison.OrdinalIgnoreCase)) {
                    continue;
                }
                // The parent's ID could be another process's by now.
                IntPtr parent = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ParentProcessID);
                if (parent == IntPtr.Zero) {
                    continue;
                }
                bool parentInJob;
                long parentStarted, started, unused;
                bool known = IsProcessInJob(parent, job, out parentInJob);
                bool timed = GetProcessTimes(parent, out parentStarted, out unused, out unused, out unused);
                CloseHandle(parent);
                if (!known || !parentInJob || !timed) {
                    continue;
                }
                IntPtr process = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ProcessID);
                if (process == IntPtr.Zero) {
                    continue;
                }
                // A process keeps its parent's ID after the parent ends, and Windows
                // reuses IDs, so one that's older than its parent isn't its child.
                if (GetProcessTimes(process, out started, out unused, out unused, out unused)
                    && started >= parentStarted
                    && AssignProcessToJobObject(job, process)) {
                    members.Add(entry.th32ProcessID);
                }
                CloseHandle(process);
            }
            CloseHandle(snapshot);
        }
        foreach (uint processId in members) {
            IntPtr process = OpenProcess(PROCESS_SET_INFORMATION, false, processId);
            if (process == IntPtr.Zero) {
                continue;
            }
            var state = new PowerThrottling {
                Version = PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask = PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                StateMask = PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            };
            SetProcessInformation(process, ProcessPowerThrottling, ref state, Marshal.SizeOf<PowerThrottling>());
            CloseHandle(process);
        }
    }

    // Quotes a word as CommandLineToArgvW and C runtimes read it.
    public static string Quote(string argument) {
        if (argument.Length > 0 && argument.IndexOfAny(new[] { ' ', '\t', '\n', '\v', '"' }) < 0) {
            return argument;
        }
        var quoted = new StringBuilder("\"");
        int backslashes = 0;
        foreach (char character in argument) {
            if (character == '\\') {
                backslashes++;
            } else if (character == '"') {
                quoted.Append('\\', backslashes * 2 + 1).Append('"');
                backslashes = 0;
            } else {
                quoted.Append('\\', backslashes).Append(character);
                backslashes = 0;
            }
        }
        return quoted.Append('\\', backslashes * 2).Append('"').ToString();
    }

    // A process that can't join the job is ended: left suspended, it would hold the
    // standard handles open, and whoever reads this one's output would wait forever.
    public static int Run(string commandLine) {
        var startupInfo = new StartupInfo { cb = Marshal.SizeOf<StartupInfo>() };
        ProcessInformation information;
        if (!CreateProcessW(null, (commandLine + '\0').ToCharArray(), IntPtr.Zero, IntPtr.Zero, true, CREATE_SUSPENDED, IntPtr.Zero, null, ref startupInfo, out information)) {
            throw new System.ComponentModel.Win32Exception();
        }
        bool running = false;
        try {
            // Some Store apps' aliases start their program in a job of its own, which can't
            // join this one.
            if (!AssignProcessToJobObject(job, information.hProcess)) {
                var error = new System.ComponentModel.Win32Exception();
                throw new InvalidOperationException(
                    "Windows didn't let the command's process join RunLightly's job: " + error.Message + " It was ended before it ran. "
                    + "Some Store apps' aliases in %LOCALAPPDATA%\\Microsoft\\WindowsApps, like python.exe and winget.exe, start their program in a job of its own: "
                    + "give RunLightly the path of the program itself, like one outside WindowsApps that Get-Command <name> -All lists.",
                    error);
            }
            if (ResumeThread(information.hThread) == uint.MaxValue) {
                throw new System.ComponentModel.Win32Exception();
            }
            running = true;
            WaitForSingleObject(information.hProcess, INFINITE);
            int exitCode;
            if (!GetExitCodeProcess(information.hProcess, out exitCode)) {
                throw new System.ComponentModel.Win32Exception();
            }
            return exitCode;
        } finally {
            if (!running) {
                TerminateProcess(information.hProcess, 1);
                WaitForSingleObject(information.hProcess, INFINITE);
            }
            CloseHandle(information.hThread);
            CloseHandle(information.hProcess);
        }
    }
}
'@

$processors = [Lightly]::EfficientProcessors()
$jobName = "KGames RunLightly $([Guid]::NewGuid().ToString('N'))"
[Lightly]::Confine($jobName, $processors, $percent)
$env:KGAMES_LIGHT_JOB = $jobName
[Lightly]::LowerIoAndMemoryPriority()
[Lightly]::WatchJob()

# Build servers would run outside the job, and outlive it.
$env:DOTNET_CLI_USE_MSBUILD_SERVER = '0'
$env:MSBUILDDISABLENODEREUSE = '1'
$env:UseSharedCompilation = 'false'
# As many jobs as the cap is worth in cores, for steady work instead of bursts.
$cores = [System.Numerics.BitOperations]::PopCount($processors)
$share = [Math]::Max(1, [Math]::Round([Lightly]::ProcessorCount * $percent / 100))
$jobs = [Math]::Min($cores, $share)
$env:CARGO_BUILD_JOBS = [string]$jobs
$env:RUST_TEST_THREADS = [string]$jobs
# Library/graphics reads it.
$env:KGAMES_GPU_PRIORITY = 'Idle'

# What isn't a program runs in this script again, in a PowerShell in the job.
if ($program) {
    $line = (@($program) + $words | ForEach-Object { [Lightly]::Quote($_) }) -join ' '
} else {
    $line = (@([Environment]::ProcessPath, '-NoProfile', '-File', $PSCommandPath, $args[0]) | ForEach-Object { [Lightly]::Quote($_) }) -join ' '
}
$exitCode = [Lightly]::Run($line)
# Shells often show only the low byte of an exit code.
if ($exitCode -lt 0 -or $exitCode -gt 255) {
    [Console]::Error.WriteLine(('RunLightly: the command exited with 0x{0:X8}' -f $exitCode))
}
exit $exitCode
