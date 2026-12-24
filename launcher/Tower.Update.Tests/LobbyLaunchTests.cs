using Tower.Launcher;
using Xunit;

namespace Tower.Update.Tests;

public class LobbyLaunchTests
{
    static LobbyRoom Room(ulong id=1, int players=1) => new LobbyRoom {
        Id=id, Name="room", Version="2.1.0", Players=players, Max=4, Open=true,
        Password="automatic-connection-secret", PasswordFingerprint=LobbyLaunch.Fingerprint("automatic-connection-secret")
    };
    [Fact]
    public void Quick_join_only_selects_open_compatible_public_rooms()
    {
        var closed=Room(1); closed.Open=false;
        var privateRoom=Room(2); privateRoom.Locked=true;
        var started=Room(3); started.Started=true;
        var wrong=Room(4); wrong.Version="old";
        var full=Room(5,4);
        var invalid=Room(6,0);
        var free=Room(7); var nearlyFull=Room(8,3);
        var rooms=new[]{closed,privateRoom,started,wrong,full,invalid,free,nearlyFull};
        Assert.Equal(8ul,LobbyLaunch.QuickCandidate(rooms,"2.1.0")?.Id);
        Assert.Null(LobbyLaunch.QuickCandidate(rooms.Take(6),"2.1.0"));
        Assert.NotNull(LobbyLaunch.JoinError(closed,"2.1.0"));
        Assert.Null(LobbyLaunch.JoinError(privateRoom,"2.1.0"));
    }
    [Theory]
    [InlineData("T-0123-4567-89AB-CDEF", "T0123456789ABCDEF")]
    [InlineData(" t0123456789abcdef ", "T0123456789ABCDEF")]
    [InlineData("", null)]
    [InlineData("1234", null)]
    [InlineData("T0123456789ABCDEG", null)]
    [InlineData("T0123456789ABCDEFF", null)]
    public void Room_codes_have_one_canonical_form(string text,string? expected)
        => Assert.Equal(expected,LobbyLaunch.NormalizeRoomCode(text));
    [Fact]
    public void Room_codes_are_generated_independently_of_connection_passwords()
    {
        var codes=Enumerable.Range(0,100).Select(_=>LobbyLaunch.NewRoomCode()).ToArray();
        Assert.Equal(codes.Length,codes.Distinct().Count());
        Assert.All(codes,code=>Assert.Equal(code,LobbyLaunch.NormalizeRoomCode(code)));
    }
    [Fact]
    public void Wrong_private_password_and_missing_verifier_block_launch()
    {
        var hash = LobbyLaunch.Fingerprint("derived-correct-password");
        Assert.Null(LobbyLaunch.PasswordError(true, "derived-correct-password", hash));
        Assert.Null(LobbyLaunch.PasswordError(true, "derived-correct-password", hash.ToUpperInvariant()));
        Assert.Contains("密码错误", LobbyLaunch.PasswordError(true, "derived-wrong-password", hash));
        Assert.NotNull(LobbyLaunch.PasswordError(true, "anything", ""));
        Assert.NotNull(LobbyLaunch.PasswordError(true, "anything", new string('z', 64)));
        Assert.Null(LobbyLaunch.PasswordError(false, "legacy-public-password", ""));
        Assert.NotNull(LobbyLaunch.PasswordError(false, "stale-public-password", hash));
    }
    [Theory]
    [InlineData(true, false, false, false)]
    [InlineData(false, true, false, false)]
    [InlineData(false, false, true, false)]
    [InlineData(false, false, false, true)]
    public void Busy_launch_rejects_configuration_changes(bool game, bool launching, bool worker, bool updating)
    {
        Assert.NotNull(LobbyLaunch.BlockReason(game, launching, worker, updating));
    }

    [Fact]
    public void Idle_launch_is_allowed_and_password_fingerprint_is_exact()
    {
        Assert.Null(LobbyLaunch.BlockReason(false, false, false, false));
        Assert.Equal("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", LobbyLaunch.Fingerprint("abc"));
        Assert.NotEqual(LobbyLaunch.Fingerprint("abc"), LobbyLaunch.Fingerprint("Abc"));
    }

    [Theory]
    [InlineData("3.0.0-beta.2", "")]
    [InlineData("v149", "")]
    [InlineData("149-E-EA2D9C32AB630CE1", "erte")]
    [InlineData("149-C-B27B4C45442BD836", "convergence")]
    [InlineData("149-S-0123456789ABCDEF", "shs")]
    [InlineData("149-EC-0123456789ABCDEF", "erte-convergence")]
    [InlineData("149-ES-0123456789ABCDEF", "erte-shs")]
    [InlineData("149-CS-0123456789ABCDEF", "convergence-shs")]
    [InlineData("149-ECS-0123456789ABCDEF", "erte-convergence-shs")]
    [InlineData("149-X-0123456789ABCDEF", null)]
    public void Expansion_version_codes_parse_cleanly(string version, string? expectedPack)
        => Assert.Equal(expectedPack, LobbyLaunch.ParseExpansionId(version));

    [Fact]
    public void Expansion_sync_evaluation_handles_all_states_strictly()
    {
        var ready = new HashSet<string> { "erte", "convergence" };
        var versions = new Dictionary<string, string>
        {
            [""] = "3.0.0-beta.2",
            ["erte"] = "149-E-EA2D9C32AB630CE1",
            ["convergence"] = "149-C-B27B4C45442BD836",
        };
        RoomExpansionSync Eval(string roomVer, string activePack, string activeVer) =>
            LobbyLaunch.EvaluateExpansionSync(
                new LobbyRoom { Id = 1, Name = "r", Version = roomVer, Players = 1, Max = 4, Open = true },
                activePack, activeVer,
                id => ready.Contains(id),
                id => id == "erte-convergence" && ready.Contains("erte") && ready.Contains("convergence"),
                id => versions.TryGetValue(id, out var v) ? v : null,
                ready);

        // 1. Same pack & hash -> synced
        var synced = Eval("149-E-EA2D9C32AB630CE1", "erte", "149-E-EA2D9C32AB630CE1");
        Assert.Equal("synced", synced.State);
        Assert.True(synced.CanJoin);

        // 2. Active is base, room is erte, local erte ready & hash matches -> switchable
        var toErte = Eval("149-E-EA2D9C32AB630CE1", "", "3.0.0-beta.2");
        Assert.Equal("switchable", toErte.State);
        Assert.Equal("erte", toErte.RoomPack);
        Assert.True(toErte.CanJoin);

        // 3. Active is erte, room is base, base version matches -> switchable to ""
        var toBase = Eval("3.0.0-beta.2", "erte", "149-E-EA2D9C32AB630CE1");
        Assert.Equal("switchable", toBase.State);
        Assert.Equal("", toBase.RoomPack);
        Assert.True(toBase.CanJoin);

        // 4. Combo pack whose singles are ready -> combinable (cannot join yet)
        var combo = Eval("149-EC-AAAAAAAAAAAAAAAA", "", "3.0.0-beta.2");
        Assert.Equal("combinable", combo.State);
        Assert.Equal("erte-convergence", combo.RoomPack);
        Assert.False(combo.CanJoin);

        // 5. Missing pack (shs not installed) -> missing (reports shs)
        var missing = Eval("149-ES-BBBBBBBBBBBBBBBB", "", "3.0.0-beta.2");
        Assert.Equal("missing", missing.State);
        Assert.Equal(new[] { "shs" }, missing.MissingSingles);
        Assert.False(missing.CanJoin);

        // 6. Same pack installed but hash differs -> mismatch (blocked)
        var mismatch = Eval("149-C-FFFFFFFFFFFFFFFF", "", "3.0.0-beta.2");
        Assert.Equal("mismatch", mismatch.State);
        Assert.Equal("convergence", mismatch.RoomPack);
        Assert.False(mismatch.CanJoin);

        // 7. Unknown custom pack code not installed locally -> unknown (blocked)
        var unknown = Eval("149-Z-1111111111111111", "", "3.0.0-beta.2");
        Assert.Equal("unknown", unknown.State);
        Assert.False(unknown.CanJoin);
    }

    [Fact]
    public void Preset_room_names_and_host_sanitization_block_free_text()
    {
        foreach (var tag in LobbyLaunch.AllowedTags)
        {
            foreach (var place in LobbyLaunch.AllowedPlaces)
            {
                var built = LobbyLaunch.BuildSafeRoomName(tag, place, "4829");
                Assert.Equal($"{tag} · {place} #4829", built);
                Assert.True(LobbyLaunch.IsSafeRoomName(built));
                Assert.Equal(built, LobbyLaunch.SanitizeRoomName(built, "T0123456789ABCDEF", 99));
            }
        }

        var validTag = LobbyLaunch.AllowedTags[0];
        Assert.Null(LobbyLaunch.BuildSafeRoomName("自定义标签", "宁姆格福", "4829"));
        Assert.Null(LobbyLaunch.BuildSafeRoomName(validTag, "自定义地点", "4829"));
        Assert.Null(LobbyLaunch.BuildSafeRoomName(validTag, "宁姆格福", "123"));
        Assert.Null(LobbyLaunch.BuildSafeRoomName(validTag, "宁姆格福", "12A4"));

        foreach (var bad in new[] { "", "任意敏感文本", $"{validTag} · 自定义 #4829", "自定义 · 宁姆格福 #4829", $"{validTag} · 宁姆格福 #4829 ", $"{validTag} · 宁姆格福 #4829 extra", $"{validTag}·宁姆格福#4829" })
        {
            var trimmedBad = bad.Trim();
            if (trimmedBad == $"{validTag} · 宁姆格福 #4829") continue;
            Assert.False(LobbyLaunch.IsSafeRoomName(bad), $"should reject: {bad}");
            Assert.Equal("联机房间 · #CDEF", LobbyLaunch.SanitizeRoomName(bad, "T0123456789ABCDEF", 42));
        }

        Assert.Equal("联机房间 · #0042", LobbyLaunch.SanitizeRoomName("任意文本", "", 10042));
        Assert.Equal("褪色者 #CDEF", LobbyLaunch.SanitizeHostName("T0123456789ABCDEF", 99));
        Assert.Equal("褪色者 #0042", LobbyLaunch.SanitizeHostName("", 10042));
    }
}
