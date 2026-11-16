-- Applied from the package, including already seeded user profiles.
local M = {}
function M.setup()
  vim.opt.mouse='a'
  vim.opt.number=true
  vim.opt.relativenumber=true
  local group=vim.api.nvim_create_augroup('LumenDisplay',{clear=true})
  local function document()
    if vim.bo.buftype=='' and vim.api.nvim_win_get_config(0).relative=='' then
      vim.wo.number=true
      vim.wo.relativenumber=true
    end
  end
  -- Do not force window options on focus changes: Zen and explicit :set nonu
  -- must survive sidebar open/close, without shifting preview coordinates.
  vim.api.nvim_create_autocmd('FileType',{group=group,callback=document})
  document()
  if vim.bo.filetype=='lumenimage' then vim.wo.number=false;vim.wo.relativenumber=false end
end
return M
