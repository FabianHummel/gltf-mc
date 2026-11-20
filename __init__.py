import logging
import os
import subprocess
from hashlib import sha256
from pathlib import Path
from typing import ClassVar

from beet import (
    Context,
    ErrorMessage,
    Model,
    NamespaceFileScope,
    TextFile,
    Texture,
    subproject,
)


class GltfAsset(TextFile):
    scope: ClassVar[NamespaceFileScope] = ("models",)
    extension: ClassVar[str] = ".glb"


logger = logging.getLogger(__name__)


def beet_default(ctx: Context):
    ctx.require(subproject({"extend": Path(__file__).parent / "beet.json"}))

    ctx.assets.extend_namespace.append(GltfAsset)

    yield

    gltf_assets: dict[str, GltfAsset] = ctx.assets[GltfAsset]

    config = ctx.meta.get("gltf-mc") or {}
    bin = config.get("binary") or "gltf-mc"

    for [path, asset] in gltf_assets.items():
        (asset_dir, tex_ns) = convert_asset(path, bin, asset, ctx)

        if not asset_dir.is_dir():
            ctx.assets.models[path] = Model(source_path=asset_dir.with_suffix(".json"))
            ctx.assets.textures[tex_ns] = Texture(source_path=asset_dir.with_suffix(".png"))
        else:
            for file in os.listdir(asset_dir):
                filename = os.fsdecode(file)
                print(filename)

    ctx.assets[GltfAsset].clear()


def convert_asset(
    path: str, bin: str, glb: GltfAsset, ctx: Context
) -> tuple[Path, str]:
    tex_ns = path.replace(":", ":item/")
    tex = ctx.assets.textures.get(tex_ns)
    if tex is None:
        raise ErrorMessage(
            f"Could not find matching texture ('{tex_ns}') for model '{path}'"
        )

    cache = ctx.cache.get(__name__)

    cached_asset_path = cache.directory / sha256(path.encode("utf-8")).hexdigest()

    if (
        not cache.has_changed(glb.source_path, tex.source_path)
        and cached_asset_path.exists()
    ):
        return (
            cached_asset_path,
            tex_ns,
        )

    logger.info(f' → Generating "{path}"')

    try:
        subprocess.run(
            args=[
                bin,
                "--glb",
                glb.source_path,
                "--texture",
                tex.source_path,
                "--output-model",
                str(cached_asset_path),
                "--output-texture",
                str(cached_asset_path),
                "--texture-namespace",
                tex_ns,
            ],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            text=True,
        )

        return (
            cached_asset_path,
            tex_ns,
        )

    except subprocess.CalledProcessError as e:
        raise ErrorMessage(e.stderr.strip())
