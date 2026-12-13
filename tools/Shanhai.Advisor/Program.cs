namespace Shanhai.Advisor;

internal static class Program
{
    [STAThread]
    private static int Main(string[] args)
    {
        if (args is ["--self-test"]) return SelfTest.Run();
        if (args is ["--probe", var mode]) return SelfTest.ProbeAsync(mode).GetAwaiter().GetResult();
        Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        using var instance = new Mutex(true, @"Local\Shanhai.Advisor.Window", out var first);
        if (!first) return 0;
        using var window = new AdvisorWindow();
        Application.Run(window);
        return 0;
    }
}
