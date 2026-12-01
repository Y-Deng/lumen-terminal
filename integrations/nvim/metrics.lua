-- Same contract as the native terminal and Lcode; independent of user settings.
local directory = vim.fs.dirname(vim.fs.dirname(debug.getinfo(1, 'S').source:sub(2)))
local path = vim.fs.joinpath(directory, 'display-metrics.json')
local file = assert(io.open(path, 'r'), 'Missing Lumen display metrics: '..path)
local bytes = file:read('*a'); file:close()
local metrics = vim.json.decode(bytes)
for _, key in ipairs({'cell_width','cell_height','font_size','text_baseline','rich_pixel_ratio','math_raster_scale'}) do
  assert(type(metrics[key])=='number' and metrics[key]>0 and metrics[key]<=256, 'Invalid Lumen display metric: '..key)
end
return metrics
