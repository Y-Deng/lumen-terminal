return {
  {
    "3rd/image.nvim",
    build = false,
    opts = {
      backend = "sixel",
      integrations = {
        markdown = {
          enabled = true,
          clear_in_insert_mode = false,
          download_remote_images = true,
          only_curl_image_at_cursor = true,
          filetypes = { "markdown", "vimwiki" },
          resolve_image_path = true,
        },
        neorg = {
          enabled = true,
          clear_in_insert_mode = false,
          download_remote_images = true,
          only_curl_image_at_cursor = true,
          filetypes = { "norg" },
        },
        html = { enabled = true },
        css = { enabled = true },
      },
      scale_factor = 1.0,
      max_width_window_percentage = nil,
      max_height_window_percentage = 50,
      window_overlap_clear_enabled = false,
      editor_only_render_when_focused = true,
      hijack_file_patterns = { "*.png", "*.jpg", "*.jpeg", "*.gif", "*.webp", "*.bmp", "*.pdf" },
    },
    config = function(_, opts)
      require("image").setup(opts)

      local group = vim.api.nvim_create_augroup("pdf_nav", { clear = true })

      -- Track PDF page state per buffer
      local pdf_state = {} -- { [buf] = { orig_path, current_page, total_pages } }

      local function get_total_pages(path)
        local info = vim.fn.system({ "pdfinfo", path })
        if vim.v.shell_error == 0 then
          local pages = info:match("Pages:%s+(%d+)")
          return pages and tonumber(pages) or 1
        end
        return 1
      end

      local function render_page(path, page, buf)
        local tmp = vim.fn.tempname() .. ".png"
        local cmd = { "convert", "-density", "150", path .. "[" .. (page - 1) .. "]", tmp }
        vim.fn.system(cmd)
        if vim.v.shell_error == 0 then
          vim.bo[buf].modifiable = true
          vim.api.nvim_buf_set_lines(buf, 0, -1, false, { "Page " .. page, "" })
          vim.bo[buf].modifiable = false
          require("image").hijack_buffer(tmp, vim.api.nvim_get_current_win(), buf)
        end
      end

      vim.api.nvim_create_autocmd("BufWinEnter", {
        group = group,
        pattern = "*.pdf",
        callback = function(e)
          local buf = e.buf
          local path = vim.api.nvim_buf_get_name(buf)
          if not path:match("%.pdf$") then return end

          local total = get_total_pages(path)
          pdf_state[buf] = { orig_path = path, current_page = 1, total = total }

          vim.keymap.set("n", "n", function()
            local st = pdf_state[buf]
            if not st then return end
            if st.current_page < st.total then
              st.current_page = st.current_page + 1
              render_page(st.orig_path, st.current_page, buf)
            end
          end, { buffer = buf, desc = "Next PDF page" })

          vim.keymap.set("n", "p", function()
            local st = pdf_state[buf]
            if not st then return end
            if st.current_page > 1 then
              st.current_page = st.current_page - 1
              render_page(st.orig_path, st.current_page, buf)
            end
          end, { buffer = buf, desc = "Prev PDF page" })

          vim.keymap.set("n", "gg", function()
            local st = pdf_state[buf]
            if not st then return end
            st.current_page = 1
            render_page(st.orig_path, 1, buf)
          end, { buffer = buf, desc = "First PDF page" })

          vim.keymap.set("n", "G", function()
            local st = pdf_state[buf]
            if not st then return end
            st.current_page = st.total
            render_page(st.orig_path, st.total, buf)
          end, { buffer = buf, desc = "Last PDF page" })
        end,
      })
    end,
  },
}
