# 高清菜单图集

仓库按 64 MiB 分卷保存默认和英文高清图集。构建原生 DLL、正式包或联机测试包时会调用 Python 3，检查每卷和完整文件的 SHA-256，再按需还原到 `scene-assets`。玩家安装包只包含正常的游戏资源或精简包补丁。

- 单独还原时在仓库根目录运行 `python distribution/atlas_parts.py restore`。
- 编辑图集后，在下次构建前运行 `python distribution/atlas_parts.py split`，检查并提交 `atlas-parts` 的变更。该命令同时读取两份完整图集。
- 原有图集与清单不符时，还原程序先将它备份到 `.atlas-backups/<SHA-256>/`。缺卷或校验失败时构建会停止。
