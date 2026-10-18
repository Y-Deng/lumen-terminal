-- return {
--   {
--     "saghen/blink.cmp",
--     opts = {
--       keymap = {
--         preset = "default",
--
--         ["<C-n>"] = { "fallback" },
--         ["<C-p>"] = { "fallback" },
--
--         ["<Down>"] = { "select_next", "fallback" },
--         ["<Up>"] = { "select_prev", "fallback" },
--
--         ["<Tab>"] = { "select_next", "fallback" },
--         ["<S-Tab>"] = { "select_prev", "fallback" },
--
--         ["<CR>"] = { "accept", "fallback" },
--         ["<C-e>"] = { "hide", "fallback" },
--       },
--     },
--   },
-- }

return {
  {
    "saghen/blink.cmp",
    opts = function(_, opts)
      opts.keymap = opts.keymap or {}

      opts.keymap["<Tab>"] = {
        function(cmp)
          -- 1. 如果补全菜单打开，Tab 优先选择下一个补全项
          if cmp.is_menu_visible() then
            return cmp.select_next()
          end

          -- 2. 如果补全菜单没有打开，再判断是否需要跳出括号/引号
          local col = vim.fn.col(".")
          local line = vim.fn.getline(".")
          local next_char = line:sub(col, col)

          if next_char:match("[%]%)}>'\"`;]") then
            vim.api.nvim_feedkeys(vim.api.nvim_replace_termcodes("<Right>", true, false, true), "n", false)
            return true
          end

          -- 3. 否则交给后面的 snippet_forward / fallback
          return false
        end,

        -- 4. 如果当前在 snippet 占位符中，则跳到下一个占位符
        "snippet_forward",

        -- 5. 最后执行普通 Tab 行为
        "fallback",
      }

      opts.keymap["<S-Tab>"] = {
        function(cmp)
          -- Shift + Tab：补全菜单打开时选择上一个补全项
          if cmp.is_menu_visible() then
            return cmp.select_prev()
          end

          return false
        end,

        -- snippet 中向前跳转
        "snippet_backward",

        -- 普通 Shift + Tab 行为
        "fallback",
      }
    end,
  },
}

-- return {
--   {
--     "saghen/blink.cmp",
--     opts = function(_, opts)
--       opts.keymap = opts.keymap or {}
--
--       opts.keymap["<Tab>"] = {
--         function(cmp)
--           local col = vim.fn.col(".")
--           local line = vim.fn.getline(".")
--           local next_char = line:sub(col, col)
--
--           -- 1. 如果光标右边是闭合符号，则 Tab 跳出括号
--           if next_char:match("[%]%)}>'\"`]") then
--             vim.api.nvim_feedkeys(vim.api.nvim_replace_termcodes("<Right>", true, false, true), "n", false)
--             return true
--           end
--
--           -- 2. 如果补全菜单打开，则选择下一个补全项
--           if cmp.is_menu_visible() then
--             return cmp.select_next()
--           end
--
--           -- 3. 否则交给后面的 snippet_forward / fallback
--           return false
--         end,
--
--         -- 4. 如果正在 snippet 占位符中，则 Tab 跳到下一个占位符
--         "snippet_forward",
--
--         -- 5. 最后执行普通 Tab 行为
--         "fallback",
--       }
--
--       opts.keymap["<S-Tab>"] = {
--         function(cmp)
--           if cmp.is_menu_visible() then
--             return cmp.select_prev()
--           end
--           return false
--         end,
--         "snippet_backward",
--         "fallback",
--       }
--     end,
--   },
-- }
