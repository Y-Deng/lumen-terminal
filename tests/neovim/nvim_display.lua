local root=assert(vim.env.LUMEN_HOME)
local plugin=dofile('integrations/nvim/lumen.lua')
local blocks=plugin.scan_lines({'# 标题 Heading','', '| Name | Value |','| :--- | ---: |',
  '| escaped \\| pipe | $x^2$ |','| `a|b` | 2 |','','```md','# not heading','| x |','| --- |','```'},'markdown')
assert(#plugin.scan_lines({'# Python comment','| A | B |','| --- | --- |'},'python')==0)
assert(#blocks==2,vim.inspect(blocks))
assert(blocks[1].format=='heading' and blocks[2].format=='table')
local table=vim.json.decode(blocks[2].source)
assert(table.rows[2][1]=='escaped | pipe' and table.rows[3][1]=='`a|b`')
assert(table.align[2]=='r' and blocks[2].last==6)
local media=dofile('integrations/nvim/media.lua')
media.install(function() end)
dofile('integrations/nvim/display.lua').setup()
vim.cmd('enew')
vim.api.nvim_buf_set_lines(0,0,-1,false,{'original document'})
vim.bo.modified=false
local doc=vim.api.nvim_get_current_buf()
assert(vim.wo.number and vim.wo.relativenumber and vim.o.mouse=='a')
for _,file in ipairs({'photos/01-red.png','preview.pdf','animation.gif'}) do
  vim.cmd('edit '..vim.fn.fnameescape(vim.fs.joinpath(assert(vim.env.LUMEN_IMAGE_FIXTURES),file)))
  local buf=vim.api.nvim_get_current_buf()
  assert(media.viewer(buf) and vim.bo.readonly and not vim.bo.modifiable)
  assert(not vim.wo.number)
  local maps={}
  for _,m in ipairs(vim.api.nvim_buf_get_keymap(buf,'n')) do maps[m.lhs]=m end
  assert(not maps['<Space>'],'leader was intercepted')
  maps['+'].callback();assert(media.viewer(buf).zoom==1.25)
  maps['0'].callback();assert(media.viewer(buf).zoom==1)
  maps.q.callback()
  assert(vim.api.nvim_get_current_buf()==doc and not vim.api.nvim_buf_is_valid(buf))
  assert(vim.wo.number and vim.wo.relativenumber,'document numbers not restored')
end
print('PASS: Markdown heading/table parsing, escaped pipes, code fences, PNG/PDF/GIF controls, leader, buffer close and restored numbers')
vim.wo.number=false;vim.wo.relativenumber=false
vim.cmd('vnew');vim.bo.buftype='nofile';vim.cmd('close')
assert(not vim.wo.number and not vim.wo.relativenumber,'focus change overwrote window options')
print('PASS: sidebar focus preserves explicit number settings')
