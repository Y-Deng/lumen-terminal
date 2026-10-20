local root=assert(vim.env.LUMEN_IMAGE_FIXTURES)
local cache=vim.fn.tempname();vim.fn.mkdir(cache,'p');vim.env.LUMEN_MEDIA_DIR=cache
local media=dofile('native/integrations/nvim/media.lua');media.install(function()end);media.setup()
vim.g.mapleader=' '
local leader_hits=0
vim.keymap.set('n','<Space>','<Nop>')
vim.keymap.set('n','<leader>zz',function()leader_hits=leader_hits+1 end)
local file=vim.fs.joinpath(root,'preview.pdf');local before=vim.fn.sha256(table.concat(vim.fn.readfile(file,'b'),'\n'))
vim.wo.wrap=true
vim.cmd('edit '..vim.fn.fnameescape(file));local buf=vim.api.nvim_get_current_buf();local v=media.viewer(buf)
local function ready(page)
  assert(vim.wait(22000,function() local result=media.load(file,nil,page);return result~=nil end,20),'PDF page did not load')
  assert(v.display_page==page and v.pages==2)
end
local function key(k)
  local m=vim.fn.maparg(k,'n',false,true);assert(m.nowait==1,'PDF key waits for LazyVim prefix: '..k);m.callback()
end
ready(1);assert(not vim.wo.wrap)
for _,m in ipairs(vim.api.nvim_buf_get_keymap(buf,'n')) do
  assert(m.lhs~=' ' and m.lhs~='<Space>','PDF buffer shadows the Space leader')
end
vim.api.nvim_feedkeys(' zz','xt',false)
assert(leader_hits==1 and v.page==1,'PDF consumed the Space leader or changed page')
assert(not table.concat(vim.api.nvim_buf_get_lines(buf,0,-1,false),'\n'):find('Space:page',1,true))
local old=v.display.id
key('<PageDown>');assert(v.page==2);media.load(file,nil,2)
assert(media.display(buf).id==old,'Loading erased previous PDF page')
key('<PageUp>');assert(v.page==1);ready(1)
key('n');assert(v.page==2);ready(2)
key('gg');ready(1);key('<PageDown>');ready(2);key('p');ready(1)
local input=vim.ui.input;vim.ui.input=function(_,callback)callback('2')end;key('gp');ready(2);vim.ui.input=input
key('0');key('k');ready(1);key('G');ready(2)
assert(vim.fn.sha256(table.concat(vim.fn.readfile(file,'b'),'\n'))==before,'PDF file was changed')
vim.cmd('enew');assert(vim.wo.wrap,'Viewer window options leaked into document')
vim.cmd('edit '..vim.fn.fnameescape(vim.fs.joinpath(root,'animation.gif')))
local gif=media.viewer(vim.api.nvim_get_current_buf())
key('<Space>');assert(gif.paused,'GIF pause mapping regressed')
key('<Space>');assert(not gif.paused)
vim.cmd('buffer '..buf)
vim.api.nvim_feedkeys(' zz','xt',false)
assert(leader_hits==2 and v.page==2,'Returning from GIF restored a PDF Space override')
vim.cmd('enew')
-- Hidden buffers must not defeat the eight-entry disk-cache bound.
local copies={}
for n=1,10 do
  local path=vim.fs.joinpath(cache,'viewer-'..n..'.png');copies[#copies+1]=path
  assert(vim.uv.fs_copyfile(vim.fs.joinpath(root,'photos','01-red.png'),path))
  vim.cmd('edit '..vim.fn.fnameescape(path))
  assert(vim.wait(15000,function()return media.load(path,nil,1)~=nil end,20))
  assert(#vim.fn.glob(cache..'/*.lmp',false,true)<=8,'Hidden viewer pins exceeded cache bound')
end
vim.cmd('enew')
media.reset();vim.wait(200);vim.api.nvim_exec_autocmds('VimLeavePre',{});vim.wait(100)
assert(#vim.fn.glob(cache..'/*.lmp',false,true)==0,'PDF cache leaked')
for _,path in ipairs(copies) do assert(vim.uv.fs_unlink(path)) end
vim.fn.delete(cache,'d')
print('PASS: PDF immediate paging keys, jump, latest-request wins, loading fallback, window option restoration, bounded hidden-viewer cache; source unchanged')
print('PASS: PDF preserves Space leader mappings across buffer switches; GIF Space pause unchanged')
