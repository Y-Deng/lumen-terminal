-- Real Neovim geometry, real math/media helpers; only headless UI transport is captured.
local frames={}
vim.api.nvim_ui_send=function(data)
  local value=data:match('777;lumen;(.-)\7');if value then frames[#frames+1]=vim.json.decode(vim.base64.decode(value)) end
end
local dir=vim.fn.tempname();vim.fn.mkdir(dir,'p');vim.env.LUMEN_MEDIA_DIR=dir;vim.env.TERM_PROGRAM='LumenIced'
vim.o.columns=80;vim.o.lines=24;vim.o.laststatus=0;vim.wo.number=false;vim.wo.signcolumn='no'
local source={'Heading','','$$x^2+y^2$$','','Inline $\\alpha$ end','','tail'}
vim.api.nvim_buf_set_lines(0,0,-1,false,source);vim.api.nvim_win_set_cursor(0,{1,0})
local buf=vim.api.nvim_get_current_buf();local main=vim.api.nvim_get_current_win();local tick=vim.api.nvim_buf_get_changedtick(buf)
local plugin=dofile('native/integrations/nvim/lumen.lua').setup({math_rows=3,image_rows=3})
local function last() return frames[#frames] or {items={}} end
local function count(n) plugin.refresh();assert(vim.wait(15000,function()return #last().items==n end,20),vim.inspect(last())) end
count(2)
local popbuf=vim.api.nvim_create_buf(false,true)
vim.api.nvim_buf_set_lines(popbuf,0,-1,false,{'EXPLORER'})
local popup=vim.api.nvim_open_win(popbuf,true,{relative='editor',row=2,col=25,width=20,height=5,border='single',zindex=60})
plugin.refresh();vim.wait(150);assert(#last().items==2,'Popup removed all previews')
for _,item in ipairs(last().items) do
  assert(item.clips and #item.clips>0)
  for _,c in ipairs(item.clips) do
    assert(c.col+c.width<=25 or c.col>=47 or c.row+c.height<=2 or c.row>=9,'Popup pixels are not excluded')
  end
end
vim.api.nvim_win_close(popup,true);vim.api.nvim_set_current_win(main)
vim.cmd('vnew');vim.bo.buftype='nofile';vim.api.nvim_buf_set_lines(0,0,-1,false,{'sidebar'})
plugin.refresh();vim.wait(150);assert(#last().items==2,'Sidebar removed all previews')
vim.cmd('close');vim.api.nvim_set_current_win(main)
local backdrop=vim.api.nvim_open_win(popbuf,false,{relative='editor',row=0,col=0,width=80,height=22,zindex=39})
local zen=vim.api.nvim_open_win(buf,true,{relative='editor',row=1,col=9,width=60,height=19,border='single',zindex=40})
vim.api.nvim_win_set_cursor(zen,{1,0});plugin.refresh();vim.wait(250);count(2)
for _,item in ipairs(last().items) do if not item.inline then for _,c in ipairs(item.clips) do assert(c.col>=10 and c.col+c.width<=70,'Zen window clip is wrong') end end end
vim.api.nvim_win_set_cursor(zen,{3,2});count(1)
assert(last().items[1].inline,'Cursor must reveal only its own equation')
vim.api.nvim_win_set_cursor(zen,{1,0});count(2)
vim.api.nvim_win_close(zen,true);vim.api.nvim_win_close(backdrop,true);vim.api.nvim_set_current_win(main)
assert(vim.api.nvim_buf_get_changedtick(buf)==tick and vim.deep_equal(source,vim.api.nvim_buf_get_lines(buf,0,-1,false)))
local tex={ '% fixture, never written', '\\begin{equation}', '\\frac{a}{b} \\label{eq:test} \\tag{A}', '\\end{equation}',
 'Inline $x$ end', '\\begin{tabular}{lc}', 'Name & Value \\\\', 'A & $x^2$ \\\\', '\\end{tabular}', 'tail' }
vim.api.nvim_buf_set_name(buf,vim.fs.joinpath(dir,'preview.tex'));vim.bo.filetype='tex'
vim.api.nvim_buf_set_lines(buf,0,-1,false,tex);vim.api.nvim_win_set_cursor(0,{1,0});tick=vim.api.nvim_buf_get_changedtick(buf)
count(3)
assert(#vim.diagnostic.get(buf)==0,vim.inspect(vim.diagnostic.get(buf)))
assert(vim.api.nvim_buf_get_changedtick(buf)==tick and vim.deep_equal(tex,vim.api.nvim_buf_get_lines(buf,0,-1,false)))
plugin.disable();vim.api.nvim_exec_autocmds('VimLeavePre',{});vim.wait(100)
assert(#vim.fn.glob(dir..'/*.lmp',false,true)==0,'Rich preview cache leaked')
vim.fn.delete(dir,'d')
print('PASS: sidebar, popup clipping, floating Zen, per-environment cursor reveal, native TeX equation/table; source unchanged')
