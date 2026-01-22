
# -*- mode: python ; coding: utf-8 -*-
import sys
import os
from PyInstaller.building.build_main import Analysis
from PyInstaller.building.api import PYZ, EXE

# --------------------------------------------------------------------------
# 专门用于打包 'tdms_cli.py' - 纯命令行 (CLI) 版本
# 移除了所有 Tkinter 和 psutil 依赖，减小体积。
# --------------------------------------------------------------------------

# ==========================================================================
# 1. Analysis - 分析阶段
# ==========================================================================
a = Analysis(
    ['tdms_cli.py'],
    pathex=[os.getcwd()],

    binaries=[],
    datas=[],

    # 关键的隐式导入：确保多进程/numpy/nptdms核心模块被包含
    hiddenimports=[
        'nptdms',
        'concurrent.futures',
        'multiprocessing.pool',
        'multiprocessing.spawn',
        'numpy.core._dtype_ctypes',
        'numpy.lib.format',
        'numpy.core.multiarray',
        'numpy.core.numeric',
        'numpy.core.umath',
        'numpy.random',
        'numpy.core._methods',
        'numpy.core._asarray',
        'numpy.core.fromnumeric',
        'numpy.core._ufunc_config',
    ],
    # 明确排除 GUI/监控相关的模块
    excludes=[
        'tkinter',
        'psutil',
        'matplotlib',
        'scipy'
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    noarchive=False,
    optimize=0,
)

# ==========================================================================
# 2. PYZ - 压缩阶段 (针对 OneFile)
# ==========================================================================
pyz = PYZ(a.pure)

# ==========================================================================
# 3. EXE - 可执行文件构建 (OneFile 模式)
# 必须使用 console=True
# ==========================================================================
exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.datas,

    # OneFile 模式：将所有内容打包到单个exe中
    exclude_binaries=False,  # 在onefile模式下设为False

    name='tdms_cli', # EXE 文件名改为 tdms_cli.exe
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=True,
    console=True, # 必须为 True 支持多进程和命令行
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,

    # OneFile 模式设置
    onefile=True,  # 创建单文件可执行文件
)

