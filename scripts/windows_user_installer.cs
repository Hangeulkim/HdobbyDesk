// Compile with Framework64 csc /target:winexe /platform:x64
// /r:System.IO.Compression.dll /r:System.IO.Compression.FileSystem.dll
// /resource:bundle.zip,payload /resource:bundle.sha256,digest
// bundle.sha256 contains the ASCII SHA256 hex digest of bundle.zip.
using System;
using System.IO;
using System.IO.Compression;
using System.Diagnostics;
using System.Reflection;
using System.Security.Cryptography;
using System.Windows.Forms;
using System.Threading;

class UserInstaller {
    const string Name = "HdobbyDesk";
    const string Exe = "hdobbydesk.exe";
    const int Build = 2155;
    static bool Same(string a, string b) {
        return string.Equals(a, b, StringComparison.OrdinalIgnoreCase);
    }

    static void Unpack(string stage) {
        Assembly a = Assembly.GetExecutingAssembly();
        using (Stream src = a.GetManifestResourceStream("payload"))
        using (var expected = new StreamReader(a.GetManifestResourceStream("digest")))
        using (var sha = SHA256.Create()) {
            if (!Same(BitConverter.ToString(sha.ComputeHash(src)).Replace("-", ""), expected.ReadToEnd().Trim()))
                throw new InvalidDataException("Package checksum mismatch.");
            src.Position = 0;
            using (var zip = new ZipArchive(src)) {
                foreach (var entry in zip.Entries) {
                    string path = Path.GetFullPath(Path.Combine(stage, entry.FullName));
                    if (!path.StartsWith(stage + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase)
                        || entry.FullName.Contains(":")) throw new InvalidDataException();
                    Directory.CreateDirectory(Path.GetDirectoryName(path));
                    if (entry.Name.Length > 0) entry.ExtractToFile(path);
                }
            }
        }
        foreach (string file in new [] {Exe, @"data\app.so", "flutter_windows.dll"})
            if (!File.Exists(Path.Combine(stage, file))) throw new InvalidDataException();
    }

    [STAThread]
    static int Main(string[] args) {
        bool verify = args.Length == 1 && args[0] == "--verify-only";
        bool auto = args.Length == 1 && args[0] == "--silent-install";
        if (args.Length != 0 && !verify && !auto) return 2;
        string root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs");
        string stage = Path.Combine(root, "HdobbyDesk-stage-" + Guid.NewGuid().ToString("N"));
        string target = Path.Combine(root, Name + "-PQ-" + Build);
        string old = Path.Combine(root, Name + "-PQ-" + (Build - 1), Exe);
        string link = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), Name + ".lnk");
        bool created;
        using (var guard = new Mutex(true, @"Local\HdobbyDeskUserInstall", out created)) {
            if (!created) return 3;
            try {
                if (!verify && !auto && MessageBox.Show("Install HdobbyDesk PQ " + Build +
                    " for this user and open it now?", Name, MessageBoxButtons.OKCancel) != DialogResult.OK) return 4;
                Directory.CreateDirectory(stage);
                Unpack(stage);
                if (verify) return 0;
                dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
                dynamic shortcut = shell.CreateShortcut(link);
                if (Directory.Exists(target) || (File.Exists(link) && !Same(shortcut.TargetPath, old))
                    || (auto && (!File.Exists(link) || !File.Exists(old))))
                    throw new IOException("This installer requires a clean destination and the standard per-user shortcut.");
                var processes = Process.GetProcessesByName("hdobbydesk");
                Process main = null;
                int session = Process.GetCurrentProcess().SessionId;
                foreach (var p in processes) {
                    if (p.SessionId != session || p.HasExited) continue;
                    if (!Same(p.MainModule.FileName, old) || (p.MainWindowHandle != IntPtr.Zero &&
                        (p.MainWindowTitle != Name || main != null)))
                        throw new IOException("Close other HdobbyDesk windows first.");
                    if (p.MainWindowHandle != IntPtr.Zero) main = p;
                }
                if (auto && main == null) return 5;
                if (main != null && !main.CloseMainWindow()) throw new IOException("Close HdobbyDesk first.");
                foreach (var p in processes)
                    if (!p.HasExited && p.SessionId == session && !p.WaitForExit(15000))
                        throw new IOException("HdobbyDesk is still running. Exit it and retry.");
                Directory.Move(stage, target);
                try {
                    string exe = Path.Combine(target, Exe);
                    Process.Start(new ProcessStartInfo(exe) {WorkingDirectory = target, UseShellExecute = false});
                    shortcut.TargetPath = exe;
                    shortcut.WorkingDirectory = target;
                    shortcut.IconLocation = exe + ",0";
                    shortcut.Save();
                } catch {
                    if (File.Exists(old)) Process.Start(old);
                    throw;
                }
                return 0;
            } catch (Exception ex) {
                if (!verify) MessageBox.Show(ex.Message, Name, MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return 1;
            } finally {
                if (Directory.Exists(stage)) Directory.Delete(stage, true);
            }
        }
    }
}
