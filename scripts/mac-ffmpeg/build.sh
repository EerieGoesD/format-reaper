#!/bin/bash
# Builds the LGPL FFmpeg (ffmpeg + ffprobe) that ships inside the Mac App Store
# version: one universal file each (Intel and Apple chips), macOS 13 and later,
# every codec library built in, so nothing outside the app is needed.
# Same libraries and versions as ../android-ffmpeg (sources.txt there).
#
#   brew install nasm meson ninja cmake pkgconf
#   scripts/mac-ffmpeg/build.sh <folder holding the tarballs from ../android-ffmpeg/sources.txt>
#
# Output in vendor/ffmpeg/mac (not in git): ffmpeg, ffprobe, configure-<arch>.log.
# WORK=<folder> picks where it builds (about 2 GB); ARCHS="arm64" builds one;
# SKIP_LIBS=1 reuses the codec libraries already built in WORK and redoes
# only FFmpeg itself.
set -euo pipefail
DL=$(cd "$1" && pwd)
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
WORK=${WORK:-${TMPDIR:-/tmp}/fr-mac-ffmpeg}
OUT=$ROOT/vendor/ffmpeg/mac
MIN=13.0
JOBS=$(sysctl -n hw.ncpu)
SDK=$(xcrun --sdk macosx --show-sdk-path)
BUILD_HOST=$(uname -m)-apple-darwin
export SDKROOT=$SDK
mkdir -p "$OUT"

for ARCH in ${ARCHS:-x86_64 arm64}; do
  case $ARCH in
    x86_64) HOST=x86_64-apple-darwin; VPXT=x86_64-darwin20-gcc; MESONCPU=x86_64; AOMTC=x86_64-macos.cmake ;;
    # aarch64, not arm: opus reads "arm" as 32-bit ARM and builds its
    # 32-bit assembly, which the 64-bit compiler refuses.
    arm64)  HOST=aarch64-apple-darwin; VPXT=arm64-darwin20-gcc;  MESONCPU=aarch64; AOMTC=arm64-macos.cmake ;;
  esac
  P=$WORK/$ARCH/prefix; S=$WORK/$ARCH/src
  if [ "${SKIP_LIBS:-0}" != 1 ]; then rm -rf "$WORK/$ARCH"; fi
  mkdir -p "$P" "$S"
  FL="-arch $ARCH -mmacosx-version-min=$MIN -isysroot $SDK"
  export CC="xcrun clang" CXX="xcrun clang++"
  export CFLAGS="-O2 $FL" CXXFLAGS="-O2 $FL" LDFLAGS="$FL"
  export PKG_CONFIG_PATH=$P/lib/pkgconfig PKG_CONFIG_LIBDIR=$P/lib/pkgconfig
  cd "$S"
  if [ "${SKIP_LIBS:-0}" != 1 ]; then for f in "$DL"/*.tar.*; do tar xf "$f"; done; fi
  AT="--build=$BUILD_HOST --host=$HOST --prefix=$P --enable-static --disable-shared --with-pic"
  log() { echo "[$ARCH] $1 $(date +%H:%M:%S)"; }

  if [ "${SKIP_LIBS:-0}" != 1 ]; then
  log libogg;    (cd libogg-1.3.5 && ./configure $AT >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  log libvorbis; # Its configure asks the linker for -force_cpusubtype_ALL, which today's
  # Apple linker refuses.
  (cd libvorbis-1.3.7 && sed -i '' 's/-force_cpusubtype_ALL//g' configure && ./configure $AT --with-ogg=$P --disable-examples >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  log opus;      (cd opus-1.5.2 && ./configure $AT --disable-doc --disable-extra-programs >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  log lame;      (cd lame-3.100 && ./configure $AT --disable-frontend --disable-decoder >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  log libwebp;   (cd libwebp-1.5.0 && ./configure $AT --disable-libwebpdemux --disable-gl --disable-sdl --disable-png --disable-jpeg --disable-tiff --disable-gif --disable-wic >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  log libvpx
  if [ $ARCH = x86_64 ]; then VPXAS="--as=nasm"; else VPXAS=""; fi
  (cd libvpx-1.15.2 && CC=clang CXX=clang++ LD=clang ./configure --target=$VPXT --prefix=$P $VPXAS \
      --extra-cflags="$FL" --extra-cxxflags="$FL" \
      --disable-examples --disable-tools --disable-docs --disable-unit-tests --enable-pic --enable-vp9-highbitdepth >/dev/null \
      && make -j$JOBS >/dev/null && make install >/dev/null)
  log libaom
  # NASM 3 lists its optimisation switch as "-Oflags...", not "-Ox", and
  # libaom's check reads that as no multipass support (it has it).
  sed -i '' 's/MATCHES "-Ox"/MATCHES "-O"/' libaom-3.12.1/build/cmake/aom_optimization.cmake
  mkdir -p aom-b && (cd aom-b && CC=clang CXX=clang++ cmake ../libaom-3.12.1 -G Ninja \
      -DCMAKE_TOOLCHAIN_FILE=../libaom-3.12.1/build/cmake/toolchains/$AOMTC \
      -DCMAKE_OSX_DEPLOYMENT_TARGET=$MIN -DCMAKE_OSX_SYSROOT=$SDK -DCMAKE_INSTALL_PREFIX=$P -DCMAKE_BUILD_TYPE=Release \
      -DENABLE_DOCS=0 -DENABLE_EXAMPLES=0 -DENABLE_TESTS=0 -DENABLE_TESTDATA=0 -DENABLE_TOOLS=0 -DBUILD_SHARED_LIBS=0 \
      -DCONFIG_AV1_DECODER=0 -DCONFIG_RUNTIME_CPU_DETECT=1 >/dev/null && ninja >/dev/null && ninja install >/dev/null)
  log dav1d
  cat > cross.txt <<EOF
[binaries]
c = ['clang', '-arch', '$ARCH']
ar = 'ar'
strip = 'strip'
[built-in options]
c_args = ['-mmacosx-version-min=$MIN', '-isysroot', '$SDK']
c_link_args = ['-mmacosx-version-min=$MIN', '-isysroot', '$SDK']
[host_machine]
system = 'darwin'
cpu_family = '$MESONCPU'
cpu = '$MESONCPU'
endian = 'little'
EOF
  (cd dav1d-1.5.1 && CFLAGS= LDFLAGS= meson setup b --cross-file ../cross.txt --prefix=$P --libdir=lib --default-library=static \
      -Denable_tools=false -Denable_tests=false >/dev/null && ninja -C b >/dev/null && ninja -C b install >/dev/null)

  fi
  log ffmpeg
  # libaom is built as an AV1 encoder only (dav1d decodes AV1), so FFmpeg's
  # libaom decoder is switched off or it looks for aom_decoder.h.
  CROSS=""; [ $ARCH != "$(uname -m)" ] && CROSS="--enable-cross-compile"
  cd ffmpeg-9.1
  CFLAGS= LDFLAGS= ./configure --prefix=$P --arch=$ARCH --target-os=darwin $CROSS --cc=clang --cxx=clang++ \
    --sysroot=$SDK --pkg-config=pkg-config --pkg-config-flags=--static \
    --extra-cflags="$FL -I$P/include" --extra-ldflags="$FL -L$P/lib" \
    --enable-static --disable-shared --disable-doc --disable-ffplay --disable-debug \
    --disable-network --disable-indevs --disable-outdevs --disable-sdl2 --disable-xlib --disable-libxcb \
    --enable-videotoolbox --enable-audiotoolbox \
    --enable-libmp3lame --enable-libopus --enable-libvorbis --enable-libvpx --enable-libwebp --enable-libaom --enable-libdav1d \
    --disable-decoder=libaom_av1 \
    > "$OUT/configure-$ARCH.log"
  grep "^License:" "$OUT/configure-$ARCH.log"
  make -j$JOBS >/dev/null
  strip -o "$WORK/$ARCH/ffmpeg" ffmpeg
  strip -o "$WORK/$ARCH/ffprobe" ffprobe
  log done
done

if [ -f "$WORK/x86_64/ffmpeg" ] && [ -f "$WORK/arm64/ffmpeg" ]; then
  for b in ffmpeg ffprobe; do lipo -create "$WORK/x86_64/$b" "$WORK/arm64/$b" -output "$OUT/$b"; done
  cp "$WORK/x86_64/src/ffmpeg-9.1/COPYING.LGPLv2.1" "$OUT/LICENSE.txt"
  lipo -info "$OUT/ffmpeg" "$OUT/ffprobe"
  # Nothing may load from outside macOS itself (Homebrew, /usr/local).
  if otool -L "$OUT/ffmpeg" "$OUT/ffprobe" | grep -v ':$' | grep -vE '^\s+(/usr/lib/|/System/)'; then
    echo "FFmpeg loads a library from outside macOS"; exit 1
  fi
fi
