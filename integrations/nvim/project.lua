local M={}
local uv=vim.uv

function M.canonical(path)
  if type(path)~='string' or path=='' then return nil end
  local real=uv.fs_realpath(path)
  if not real then return nil end
  real=real:gsub('\\','/')
  if #real>1 and not real:match('^%a:/$') then real=real:gsub('/$','') end
  return vim.fn.has('win32')==1 and real:lower() or real
end

function M.contains(root,path)
  local prefix=root:sub(-1)=='/' and root or root..'/'
  return path==root or path:sub(1,#prefix)==prefix
end

-- Check the lexical path before probing unrelated drives or network shares,
-- then check again on the real path to reject links leaving the project.
function M.resolve_file(root,path)
  if not root or type(path)~="string" or #path>4096 or path:find("%c") then return nil end
  local lexical=vim.fs.normalize(path,{expand_env=false})
  if vim.fn.has("win32")==1 then lexical=lexical:lower() end
  if not M.contains(root,lexical) then return nil end
  local real=M.canonical(path)
  return real and M.contains(root,real) and real or nil
end

-- Match the Lcode adapter's project discovery. A nested Git/worktree or explicit
-- marker takes precedence over a LaTeX configuration in a subdir.
function M.root(directory)
  local start=M.canonical(directory)
  if not start then return nil end
  local directory,fallback=start,nil
  while directory do
    if uv.fs_stat(vim.fs.joinpath(directory,'.lumen-root')) or uv.fs_stat(vim.fs.joinpath(directory,'.git')) then
      return directory
    end
    if not fallback then
      for _,marker in ipairs({'.latexmkrc','latexmkrc'}) do
        if uv.fs_stat(vim.fs.joinpath(directory,marker)) then fallback=directory;break end
      end
    end
    local parent=vim.fs.dirname(directory)
    if parent==directory then break end
    directory=parent
  end
  return fallback or start
end

return M
