# Cloudflare R2 更新镜像

镜像：`https://erdtree.paper2gal.com/releases`；桶：`erdtree-tower-releases`。
仅保留 2.1.0（v115）及之后的已发布版本清单；更早的数据包仅作为这些版本的增量依赖保留，不能按版本号批量删除。

主镜像发版使用 `upload_r2.py`。凭据使用本机 Wrangler 登录，不放入代码或发布包。
GitCode 使用项目发行版附件。将每个版本的 `tower-pack-vN.bin` 和 `tower-release.json` 上传至对应的 `vN` 标签，保留清单引用的历史数据包。正式版通过 GitCode 的 `releases/latest` API 查询标签，再读取该标签的清单。

```powershell
python distribution/upload_r2.py dist/mirror-v<N> --phase files
python distribution/upload_r2.py dist/mirror-v<N> --phase files --apply
# 版本文件及历史依赖通过校验后，最后更新 latest：
python distribution/upload_r2.py dist/mirror-v<N> --phase latest --apply
python distribution/check_mirror.py https://erdtree.paper2gal.com/releases --expect <N>
```

未全局安装 Wrangler 时，传入 `--wrangler <bin/wrangler.js>`。上传脚本先验证本地包、拒绝覆盖不同的版本文件，在发布 latest 前验证历史包的 HTTP 206、解压和 SHA-256，并拒绝降级 latest。

旧启动器仍读取自己的 `launcher/sources.json`。迁移存储不会自动改写玩家磁盘上的地址；需要安装换源补丁，或随下一次正式更新下发新配置。旧客户端仍可通过 GitHub 获取新版配置。

## 抢先测试版（beta 通道）

启动器设置里选「抢先测试版」的玩家，检查更新时会同时读正式版 `latest/download/tower-release.json` 和测试版指针 `download/beta/tower-release.json`，测试版版本号更大时才更新到测试版；其余玩家只读 `latest`，不受影响。

```powershell
# 打包：清单标记 channel=beta，镜像目录只写 download/vN/ 与 download/beta/（不动 latest/）
python distribution/package.py --display-version 2.6.0 --beta --notes notes.md
python distribution/upload_r2.py dist/mirror-v<N> --phase files --apply
python distribution/upload_r2.py dist/mirror-v<N> --phase beta --apply
```

- GitHub：数据包与整合包上传到 v<N> 的预发布（不要标成 latest）；`tower-release.json` 上传到标签为 `beta` 的预发布并替换旧文件（启动器读 `releases/download/beta/tower-release.json`）。GitCode 使用同样的 beta 标签附件，正式版保持为最新发行版。
- 编号：测试版占用正常的递增编号；之后的正式版编号必须比测试版大，测试版玩家会自动回到正式版。
- 测试版的增量包默认相对当前正式版（`--previous` 不变），正式版发布不依赖测试版的数据包。
- 玩家在设置里切回正式版时，如果装的测试版比正式版新，启动器提示「退回正式版」，走切换版本流程（保留启动器与存档，先确认）。
