-- return {
--   {
--     "pxwg/math-conceal.nvim",
--     -- 切到 main 分支：只用 Unicode conceal，不用图片渲染引擎。
--     -- preview 分支的 virt_lines extmarks 会阻塞光标移动（jk 失效），
--     -- 且图片 extmark 恢复逻辑有 bug（行内公式离开光标就消失）。
--     main = "math-conceal",
--     opts = {
--       conceal = { "greek", "script", "math", "font", "delim", "phy" },
--       ft = { "plaintex", "tex", "context", "bibtex", "markdown", "typst" },
--       -- 不启用 image，不构建 Rust 服务。
--       -- 需要真正的公式渲染时，用 typst-preview.nvim
--     },
--   },
-- }

return {
  "Y-Deng/math-conceal.nvim",
  branch = "fix/typst-conceal-bugs",
  build = "cargo build --release --manifest-path service/Cargo.toml",
  main = "math-conceal",
  opts = {
    conceal = { "greek", "script", "math", "font", "delim", "phy" },
    --ft = { "plaintex", "tex", "context", "bibtex", "markdown", "typst" },
    ft = {},

    image = {
      enabled = false,
      filetypes = { "typst", "markdown" },
    },
  },
}
