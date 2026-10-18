return {
  {
    "nickjvandyke/opencode.nvim",
    version = "*", -- Latest stable release
    dependencies = {
      {
        "folke/snacks.nvim",
        optional = true,
        opts = {
          input = {}, -- Enhances ask()
          picker = {
            actions = {
              opencode_send = function(...)
                return require("opencode").snacks_picker_send(...)
              end,
            },
            win = {
              input = {
                keys = {
                  -- Send selected items to opencode without closing picker
                  ["<C-g>"] = { "opencode_send", mode = { "n", "i" } },
                },
              },
            },
          },
        },
      },
    },
    config = function()
      -- Optional configuration (see lua/opencode/config.lua for all options)
      ---@type opencode.Opts
      vim.g.opencode_opts = {
        server = {
          url = "http://localhost:4096",  -- Point to specific opencode server
        },
      }

      -- Required for auto-reloading buffers when opencode edits files
      vim.o.autoread = true

      -- === Keymaps (prefix: <leader>co = Code Open) ===
      -- NOTE: Ctrl/Alt keys avoided — system-level conflicts

      -- Ask opencode: <leader>coa in normal/visual mode
      -- End prompt with a space to append instead of submit
      vim.keymap.set({ "n", "x" }, "<leader>coa", function()
        require("opencode").ask("@this: ", { submit = true })
      end, { desc = "Ask opencode" })

      -- Select from opencode prompts, commands, server controls
      vim.keymap.set({ "n", "x" }, "<leader>cos", function()
        require("opencode").select()
      end, { desc = "Select opencode" })

      -- Toggle the opencode terminal (使用 snacks.terminal 代替已被移除的 toggle)
      vim.keymap.set({ "n", "t" }, "<leader>cot", function()
        Snacks.terminal.toggle("opencode --port")
      end, { desc = "Toggle opencode terminal" })

      -- Operator: go{motion} sends motion range to opencode
      vim.keymap.set({ "n", "x" }, "go", function()
        return require("opencode").operator("@this ")
      end, { desc = "Add range to opencode", expr = true })

      -- Operator: goo sends current line to opencode
      vim.keymap.set("n", "goo", function()
        return require("opencode").operator("@this ") .. "_"
      end, { desc = "Add line to opencode", expr = true })

      -- Scroll opencode output (in normal mode)
      vim.keymap.set("n", "<leader>cok", function()
        require("opencode").command("session.half.page.up")
      end, { desc = "Scroll opencode up" })
      vim.keymap.set("n", "<leader>coj", function()
        require("opencode").command("session.half.page.down")
      end, { desc = "Scroll opencode down" })
    end,
  },
}
