// Fetch only the supplied lockfile's exact revisions. No host editor data used.
// Downloads stay outside the repository and are copied into the NEW package.
import {readFile,writeFile,mkdir,stat} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
const root=resolve(import.meta.dirname,'../..');
const dest=resolve(process.argv[2]??join(root,'../../work/iced03-plugins'));
const repos={
  LazyVim:'LazyVim/LazyVim','blink.cmp':'saghen/blink.cmp','bufferline.nvim':'akinsho/bufferline.nvim',
  catppuccin:'catppuccin/nvim','conform.nvim':'stevearc/conform.nvim','flash.nvim':'folke/flash.nvim',
  'friendly-snippets':'rafamadriz/friendly-snippets','gitsigns.nvim':'lewis6991/gitsigns.nvim',
  'grug-far.nvim':'MagicDuck/grug-far.nvim','lazy.nvim':'folke/lazy.nvim','lazydev.nvim':'folke/lazydev.nvim',
  'lualine.nvim':'nvim-lualine/lualine.nvim','mason-lspconfig.nvim':'mason-org/mason-lspconfig.nvim',
  'mason.nvim':'mason-org/mason.nvim','mini.ai':'echasnovski/mini.ai','mini.icons':'echasnovski/mini.icons',
  'mini.pairs':'echasnovski/mini.pairs','noice.nvim':'folke/noice.nvim','nui.nvim':'MunifTanjim/nui.nvim',
  'nvim-lint':'mfussenegger/nvim-lint','nvim-lspconfig':'neovim/nvim-lspconfig',
  'nvim-treesitter':'nvim-treesitter/nvim-treesitter','nvim-treesitter-textobjects':'nvim-treesitter/nvim-treesitter-textobjects',
  'nvim-ts-autotag':'windwp/nvim-ts-autotag','opencode.nvim':'nickjvandyke/opencode.nvim',
  'persistence.nvim':'folke/persistence.nvim','plenary.nvim':'nvim-lua/plenary.nvim',
  'snacks.nvim':'folke/snacks.nvim','todo-comments.nvim':'folke/todo-comments.nvim',
  'tokyonight.nvim':'folke/tokyonight.nvim','trouble.nvim':'folke/trouble.nvim',
  'ts-comments.nvim':'folke/ts-comments.nvim','vim-mma':'voldikss/vim-mma','which-key.nvim':'folke/which-key.nvim',
};
const lock=JSON.parse(await readFile(join(root,'native/integrations/nvim/profile/lazy-lock.json'),'utf8'));
const verifiedPins=JSON.parse(await readFile(join(root,'native/integrations/nvim/plugins.lock.json'),'utf8'));
await mkdir(dest,{recursive:true});
const inventory=[];
const q=s=>"'"+s.replaceAll("'","''")+"'";
for(const [name,repo] of Object.entries(repos)){
  const commit=lock[name]?.commit;
  if(!/^[a-f0-9]{40}$/.test(commit))throw Error('Missing exact pin: '+name);
  const zip=join(dest,`${name}-${commit}.zip`), target=join(dest,'plugins',name);
  if(!await stat(zip).then(()=>true,()=>false)){
    execFileSync('powershell.exe',['-NoProfile','-NonInteractive','-Command',
      `Invoke-WebRequest -UseBasicParsing -Uri ${q(`https://codeload.github.com/${repo}/zip/${commit}`)} -OutFile ${q(zip)}`],{windowsHide:true,timeout:120000});
  }
  const sha256=createHash('sha256').update(await readFile(zip)).digest('hex');
  const expected=verifiedPins.find(p=>p.name===name);
  if(!expected||expected.commit!==commit||expected.archiveSha256!==sha256)throw Error('Pinned plugin archive mismatch: '+name);
  if(!await stat(target).then(()=>true,()=>false)){
    // Skip upstream test fixtures (some exceed Windows path limits); retain
    // runtime code, queries, docs, data and all license/notices. Reject zip-slip.
    execFileSync('C:/Program Files/PowerShell/7/pwsh.exe',['-NoProfile','-NonInteractive','-Command',
      `$ErrorActionPreference='Stop'; $archive=[IO.Compression.ZipFile]::OpenRead(${q(zip)}); try { foreach($entry in $archive.Entries) { $rel=($entry.FullName -split '/',2)[1]; if(!$rel -or $rel -match '(^|/)(tests?|\\.github)(/|$)' -or $rel.EndsWith('/')) { continue }; if($rel -match '(^|/)\\.\\.(/|$)' -or [IO.Path]::IsPathRooted($rel)) { throw 'Unsafe archive entry' }; $target=Join-Path ${q(target)} $rel; [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target)) | Out-Null; [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$target,$false) } } finally { $archive.Dispose() }`],{windowsHide:true,timeout:120000});
  }
  inventory.push({name,repository:`https://github.com/${repo}`,commit,archiveSha256:sha256});
  console.log(name+' '+commit.slice(0,8));
}
await writeFile(join(dest,'inventory.json'),JSON.stringify(inventory,null,2));
console.log('PASS: '+inventory.length+' pinned offline plugins');
