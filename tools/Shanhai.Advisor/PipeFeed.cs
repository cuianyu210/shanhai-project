using System.IO.Pipes;
using System.Text.Json;

namespace Shanhai.Advisor;

internal static class PipeFeed
{
    private const string Name = "Shanhai.Advisor.v1";
    private const int MaxSnapshot = 64 * 1024;
    private static readonly JsonSerializerOptions Options = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower
    };

    public static async Task<Snapshot?> ReadAsync(CancellationToken cancellation)
    {
        using var deadline = CancellationTokenSource.CreateLinkedTokenSource(cancellation);
        deadline.CancelAfter(TimeSpan.FromSeconds(2));
        var token = deadline.Token;
        try
        {
            await using var pipe = new NamedPipeServerStream(Name, PipeDirection.In, 1,
                PipeTransmissionMode.Byte, PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly,
                MaxSnapshot, 0);
            await pipe.WaitForConnectionAsync(token).ConfigureAwait(false);
            using var frame = new MemoryStream();
            byte[] block = new byte[4096];
            while (true)
            {
                var read = await pipe.ReadAsync(block, token).ConfigureAwait(false);
                if (read == 0) break;
                if (frame.Length + read > MaxSnapshot) return null;
                frame.Write(block, 0, read);
            }
            if (frame.Length == 0) return null;
            var item = JsonSerializer.Deserialize<Snapshot>(frame.GetBuffer().AsSpan(0, (int)frame.Length), Options);
            return item is { Version: 1, Hand.Length: <= 10, Incoming: not null, Recipes: not null,
                Threats: not null, Combo: not null, AllyStatus: not null, EnemyStatus: not null } ? item : null;
        }
        catch (OperationCanceledException) when (!cancellation.IsCancellationRequested) { return null; }
        catch (JsonException) { return null; }
    }
}
