// x64 Windows portable entry point. The MSI owns service and file lifecycle.
using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.ServiceProcess;
using System.Windows.Forms;

[assembly: AssemblyTitle("HdobbyDesk Windows Service Setup")]
[assembly: AssemblyVersion("1.0.2168.0")]

class FirstRun {
    const string Name = "HdobbyDesk";
    const string Product = "{0E09B1DF-B3CE-4BA7-8E2C-E2424521CE36}";
    [DllImport("msi.dll", CharSet = CharSet.Unicode)]
    static extern int MsiQueryProductState(string product);
    static bool Installed() { return MsiQueryProductState(Product) == 5; }

    static bool HasService() {
        foreach (ServiceController s in ServiceController.GetServices()) {
            using (s) {
                if (String.Equals(s.ServiceName, Name, StringComparison.OrdinalIgnoreCase))
                    return true;
            }
        }
        return false;
    }

    static int Install() {
        string path = Path.Combine(Path.GetTempPath(), "HdobbyDesk-" + Guid.NewGuid().ToString("N") + ".msi");
        using (var src = Assembly.GetExecutingAssembly().GetManifestResourceStream("host.msi")) {
            using (var dst = new FileStream(path, FileMode.CreateNew, FileAccess.Write, FileShare.None))
                src.CopyTo(dst);
            try {
                using (var guard = File.OpenRead(path))
                using (var hash = SHA256.Create()) {
                    src.Position = 0;
                    if (!String.Equals(Convert.ToBase64String(hash.ComputeHash(src)),
                                       Convert.ToBase64String(hash.ComputeHash(guard))))
                        throw new InvalidDataException("설치 파일 검증 실패");
                    return RunInstaller(path);
                }
            } finally {
                File.Delete(path);
            }
        }
    }

    static int RunInstaller(string path) {
        var info = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory, "msiexec.exe"),
            "/i \"" + path + "\" /passive /norestart") {
            UseShellExecute = false, WorkingDirectory = Environment.SystemDirectory
        };
        using (var installer = Process.Start(info)) {
            installer.WaitForExit();
            return installer.ExitCode;
        }
    }

    [STAThread]
    static int Main(string[] args) {
        if (args.Length != 0) return 2;
        try {
            string target = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), Name);
            string exe = Path.Combine(target, "hdobbydesk.exe");
            if (!Installed()) {
                if (HasService() || Directory.Exists(target) || Process.GetProcessesByName(Name).Length != 0)
                    throw new InvalidOperationException("기존 연결을 보호하기 위해 설치를 중단했습니다. 로컬에서 기존 포터블을 종료하세요. 다른 설치본이 있으면 먼저 확인하세요.");
                if (MessageBox.Show("원격 접속용 HdobbyDesk를 Program Files에 설치하고 Windows가 시작될 때마다 LocalSystem 서비스로 실행할까요?\n\n기존 포터블의 설정과 인증 정보는 가져오지 않습니다. 설치 후 접속 설정을 확인하세요. Windows 설정의 설치된 앱에서 제거할 수 있습니다.",
                    Name, MessageBoxButtons.YesNo, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2) != DialogResult.Yes)
                    return 0;
                int result = Install();
                if (result == 1602) return 0;
                if (result == 3010) {
                    MessageBox.Show("설치를 마치려면 Windows를 다시 시작하세요.", Name);
                    return result;
                }
                if (result != 0 || !Installed())
                    throw new InvalidOperationException("설치 상태를 확인하세요. Windows Installer " + result);
            }
            using (var service = new ServiceController(Name)) {
                if (!File.Exists(exe) || service.Status != ServiceControllerStatus.Running)
                    throw new InvalidOperationException("서비스가 실행 중이 아닙니다. Windows 서비스와 설치 상태를 확인하세요.");
            }
            Process.Start(new ProcessStartInfo(exe) { WorkingDirectory = target, UseShellExecute = false });
            return 0;
        } catch (System.ComponentModel.Win32Exception e) {
            if (e.NativeErrorCode == 1223) return 0;
            MessageBox.Show(e.Message, Name);
        } catch (Exception e) {
            MessageBox.Show(e.Message, Name);
        }
        return 1;
    }
}
