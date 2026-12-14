# Docker 运行环境

`env/Dockerfile` 构建的是通用运行时基础镜像，可供多个程序使用，不包含
rustbox 或其他具体应用的入口、端口和部署目录设置。镜像基于 Bun 官方运行时，
提供 `bun`、`bash` 和 `curl`，供应用运行 JavaScript、TypeScript、shell 脚本
及网络请求。

该镜像不是编译环境，不安装 Rust 工具链，也不负责编译应用。Rust 程序应在
镜像外编译后，再由具体应用的部署配置挂载或复制到运行容器中。此通用环境
不安装 Python；需要 Python 的应用应在自己的镜像中添加对应运行时。
