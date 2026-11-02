# 一份可以实时预览的研究笔记

在编辑器中修改并保存这个文件，Lumen 桌面预览会自动更新。

## 高斯分布

$$
f(x)=\frac{1}{\sigma\sqrt{2\pi}}\exp\left[-\frac{(x-\mu)^2}{2\sigma^2}\right]
$$

它满足 $\int_{-\infty}^{\infty}f(x)\,dx=1$。

| 参数 | 含义 |
| --- | --- |
| $\mu$ | 均值 |
| $\sigma$ | 标准差 |

> 终端负责运行程序，预览面板负责阅读结果。

```python
import numpy as np
x = np.linspace(-4, 4, 201)
y = np.exp(-x**2 / 2) / np.sqrt(2 * np.pi)
```
