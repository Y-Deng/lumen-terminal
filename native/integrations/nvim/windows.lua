-- Cell rectangles owned by Neovim; higher UI windows mask only the covered pixels.
local M = {}
-- Screen coordinates are zero-based, like the protocol clip rectangles.
-- A popup covers a cell; it does not remove that cell from the document.
function M.exposed(view,row,col)
  for _,clip in ipairs(view.clips) do
    if row>=clip.row and row<clip.row+clip.height and col>=clip.col and col<clip.col+clip.width then return true end
  end
  return false
end
function M.intersect(a,b)
  local x,y=math.max(a.col,b.col),math.max(a.row,b.row)
  local r,d=math.min(a.col+a.width,b.col+b.width),math.min(a.row+a.height,b.row+b.height)
  if r>x and d>y then return {col=x,row=y,width=r-x,height=d-y} end
end
function M.subtract(rects,cover)
  local out={}
  for _,a in ipairs(rects) do
    local b=M.intersect(a,cover)
    if not b then out[#out+1]=a else
      local function add(x,y,w,h) if w>0 and h>0 then out[#out+1]={col=x,row=y,width=w,height=h} end end
      add(a.col,a.row,a.width,b.row-a.row)
      add(a.col,b.row+b.height,a.width,a.row+a.height-b.row-b.height)
      add(a.col,b.row,b.col-a.col,b.height)
      add(b.col+b.width,b.row,a.col+a.width-b.col-b.width,b.height)
    end
  end
  return out
end
function M.collect()
  local all={}
  for _,win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    local config=vim.api.nvim_win_get_config(win)
    local info=vim.fn.getwininfo(win)[1]
    if info and not config.hide and not config.external then
      local border=config.border or {}
      local function side(n)
        local c=border[n];if type(c)=='table' then c=c[1] end
        return c and c~='' and 1 or 0
      end
      local top,right,bottom,left=side(2),side(4),side(6),side(8)
      local origin=vim.fn.win_screenpos(win)
      local row,col=origin[1]-1+top,origin[2]-1+left
      all[#all+1]={win=win,z=config.zindex or 0,buf=vim.api.nvim_win_get_buf(win),
        origin={row+1,col+1},info=info,
        outer={row=row-top,col=col-left,width=info.width+left+right,height=info.height+top+bottom},
        text={row=row+(info.winbar or 0),col=col+info.textoff,width=info.width-info.textoff,height=info.height-(info.winbar or 0)}}
    end
  end
  table.sort(all,function(a,b) return a.z==b.z and a.win<b.win or a.z<b.z end)
  local screen={row=0,col=0,width=vim.o.columns,height=vim.o.lines}
  for n,a in ipairs(all) do
    local visible=M.intersect(a.text,screen);a.viewport=visible;a.clips=visible and {visible} or {}
    for j=n+1,#all do if all[j].z>0 then a.clips=M.subtract(a.clips,all[j].outer) end end
    if vim.fn.pumvisible()==1 then
      local p=vim.fn.pum_getpos()
      a.clips=M.subtract(a.clips,{row=p.row,col=p.col,width=p.width+1,height=p.height})
    end
    -- Bound frame geometry even with pathological stacks of floating windows.
    while #a.clips>64 do table.remove(a.clips) end
  end
  return all
end
return M
