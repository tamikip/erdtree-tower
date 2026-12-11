using System.Text;

// Tower.RegulationMerge.exe <其他 MOD 的 regulation.bin>   合并，结果写到 <安装目录>/regulation-merge
// Tower.RegulationMerge.exe --disable                     停用合并（删掉 <安装目录>/regulation-merge）
// 可选：--root <爬塔安装目录> --game <游戏 Game 目录>（默认：从本程序所在位置向上找安装目录，游戏目录读 GamePath.txt）
Console.OutputEncoding=Encoding.UTF8;
try {
    string? mod=null,root=null,game=null;bool disable=false;
    for(int i=0;i<args.Length;i++) {
        switch(args[i]) {
            case "--root":root=args[++i];break;
            case "--game":game=args[++i];break;
            case "--disable":disable=true;break;
            default:mod=args[i].Trim('"');break;
        }
    }
    // 整包解压的单文件里 AppContext.BaseDirectory 是临时解压目录，按 exe 本身的位置找
    root??=FindRoot(Path.GetDirectoryName(Environment.ProcessPath)??AppContext.BaseDirectory)??throw new Exception("找不到爬塔安装目录（需要 scene-assets/regulation.bin），请用 --root 指定");
    var target=Path.Combine(root,"regulation-merge");
    if(disable) {
        if(Directory.Exists(target))Directory.Delete(target,true);
        Console.WriteLine("已停用合并：下次启动使用爬塔自带的 regulation.bin。");
        return 0;
    }
    if(mod==null) {
        Console.WriteLine("用法：把其他 MOD 的 regulation.bin 拖到「合并其他MOD的regulation.cmd」上。");
        return 2;
    }
    if(!File.Exists(mod))throw new Exception($"找不到文件：{mod}");
    game??=ReadGamePath(root)??throw new Exception("找不到游戏目录：请先用启动器选好游戏，或用 --game 指定 Game 文件夹");
    var vanilla=Path.Combine(game,"regulation.bin");
    if(!File.Exists(vanilla))throw new Exception($"游戏目录里没有 regulation.bin：{game}");
    if(Sha(vanilla)==Sha(mod))throw new Exception("游戏目录里的 regulation.bin 和这个 MOD 的一样：说明之前直接覆盖过游戏文件。请先在 Steam 里「验证游戏文件完整性」恢复原版，再合并。");
    var staging=target+".tmp";
    if(Directory.Exists(staging))Directory.Delete(staging,true);
    Console.WriteLine("正在合并，大约需要一两分钟……");
    RegulationMerge.Run(vanilla,Path.Combine(root,"scene-assets","regulation.bin"),mod,null,staging);
    if(Directory.Exists(target))Directory.Delete(target,true);
    Directory.Move(staging,target);
    Console.WriteLine();
    Console.WriteLine(File.ReadAllText(Path.Combine(target,"merge-report.txt")).Split('\n').Take(12).Aggregate((a,b)=>a+"\n"+b));
    Console.WriteLine($"完成：下次启动爬塔时自动使用合并后的 regulation。完整报告：{Path.Combine(target,"merge-report.txt")}");
    Console.WriteLine("爬塔更新后需要重新合并；联机时全队要用同一份合并结果。");
    return 0;
} catch(Exception e) {
    Console.Error.WriteLine("合并失败："+e.Message);
    return 1;
}

static string? FindRoot(string start) {
    for(var dir=new DirectoryInfo(start);dir!=null;dir=dir.Parent)
        if(File.Exists(Path.Combine(dir.FullName,"scene-assets","regulation.bin")))return dir.FullName;
    return null;
}
static string? ReadGamePath(string root) {
    var file=Path.Combine(root,"GamePath.txt");
    if(!File.Exists(file))return null;
    var path=File.ReadAllText(file).Trim().Trim('"');
    return Directory.Exists(path)?path:null;
}
static string Sha(string path)=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(File.ReadAllBytes(path)));
