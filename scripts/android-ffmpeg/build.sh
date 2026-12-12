#!/bin/bash
# Builds LGPL FFmpeg (ffmpeg + ffprobe) for Android inside Docker:
#   docker run --rm -v <dl>:/dl -v <out>:/out -v <this folder>:/scripts ubuntu:24.04 bash /scripts/build.sh
# /dl holds the source tarballs (see sources.txt), /out receives
# <abi>/libffmpeg.so and <abi>/libffprobe.so (executables named .so so Android
# installs them in the app's native library folder, where they may be run).
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq build-essential nasm pkg-config cmake meson ninja-build unzip curl python3 xz-utils >/dev/null

API=24
NDK=/opt/android-ndk-r28c
if [ ! -d "$NDK" ]; then
  [ -f /dl/android-ndk-r28c-linux.zip ] || curl -sSL -o /dl/android-ndk-r28c-linux.zip https://dl.google.com/android/repository/android-ndk-r28c-linux.zip
  unzip -q /dl/android-ndk-r28c-linux.zip -d /opt
fi
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64
JOBS=$(nproc)

for ABI in ${ABIS:-arm64-v8a x86_64}; do
  case $ABI in
    arm64-v8a) TRIPLE=aarch64-linux-android; ARCH=aarch64; CPU=armv8-a; VPXT=arm64-android-gcc; MESONCPU=aarch64 ;;
    x86_64)    TRIPLE=x86_64-linux-android;  ARCH=x86_64;  CPU=x86-64;  VPXT=x86_64-android-gcc; MESONCPU=x86_64 ;;
  esac
  P=/build/$ABI/prefix; mkdir -p $P /build/$ABI/src
  export CC="$TC/bin/${TRIPLE}${API}-clang" CXX="$TC/bin/${TRIPLE}${API}-clang++"
  export AR=$TC/bin/llvm-ar RANLIB=$TC/bin/llvm-ranlib STRIP=$TC/bin/llvm-strip NM=$TC/bin/llvm-nm
  export CFLAGS="-O2 -fPIC" CXXFLAGS="-O2 -fPIC"
  export PKG_CONFIG_PATH=$P/lib/pkgconfig PKG_CONFIG_LIBDIR=$P/lib/pkgconfig
  cd /build/$ABI/src
  for f in /dl/*.tar.*; do tar xf "$f"; done
  AT="--host=$TRIPLE --prefix=$P --enable-static --disable-shared --with-pic"

  (cd libogg-1.3.5 && ./configure $AT >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  (cd libvorbis-1.3.7 && ./configure $AT --with-ogg=$P --disable-examples >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  (cd opus-1.5.2 && ./configure $AT --disable-doc --disable-extra-programs >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  (cd lame-3.100 && ./configure $AT --disable-frontend --disable-decoder >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  (cd libwebp-1.5.0 && ./configure $AT --disable-libwebpdemux --disable-gl --disable-sdl --disable-png --disable-jpeg --disable-tiff --disable-gif --disable-wic >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  (cd libvpx-1.15.2 && CROSS=${TRIPLE}- LD=$CC AS=$( [ $ABI = x86_64 ] && echo nasm || echo $CC ) ./configure --target=$VPXT --prefix=$P \
      --disable-examples --disable-tools --disable-docs --disable-unit-tests --enable-pic --enable-vp9-highbitdepth >/dev/null && make -j$JOBS >/dev/null && make install >/dev/null)
  mkdir -p aom-b && (cd aom-b && cmake ../libaom-3.12.1 -G Ninja -DCMAKE_TOOLCHAIN_FILE=$NDK/build/cmake/android.toolchain.cmake \
      -DANDROID_ABI=$ABI -DANDROID_PLATFORM=android-$API -DCMAKE_INSTALL_PREFIX=$P -DCMAKE_BUILD_TYPE=Release \
      -DENABLE_DOCS=0 -DENABLE_EXAMPLES=0 -DENABLE_TESTS=0 -DENABLE_TOOLS=0 -DBUILD_SHARED_LIBS=0 -DCONFIG_RUNTIME_CPU_DETECT=1 >/dev/null && ninja >/dev/null && ninja install >/dev/null)
  cat > cross.txt <<EOF
[binaries]
c = '$CC'
ar = '$AR'
strip = '$STRIP'
[host_machine]
system = 'android'
cpu_family = '$MESONCPU'
cpu = '$MESONCPU'
endian = 'little'
EOF
  (cd dav1d-1.5.1 && meson setup b --cross-file ../cross.txt --prefix=$P --libdir=lib --default-library=static -Denable_tools=false -Denable_tests=false >/dev/null && ninja -C b >/dev/null && ninja -C b install >/dev/null)

  cd ffmpeg-9.1
  ./configure --prefix=$P --target-os=android --arch=$ARCH --cpu=$CPU --enable-cross-compile \
    --cc=$CC --cxx=$CXX --ar=$AR --ranlib=$RANLIB --strip=$STRIP --nm=$NM --pkg-config=pkg-config --pkg-config-flags=--static \
    --enable-pic --enable-static --disable-shared --disable-doc --disable-ffplay --disable-debug \
    --enable-jni --enable-mediacodec \
    --enable-libmp3lame --enable-libopus --enable-libvorbis --enable-libvpx --enable-libwebp --enable-libaom --enable-libdav1d \
    --extra-cflags="-I$P/include" --extra-ldflags="-L$P/lib" --extra-libs="-lm" >/build/$ABI/ffconf.log
  grep "^License:" /build/$ABI/ffconf.log
  make -j$JOBS >/dev/null
  mkdir -p /out/$ABI
  $STRIP -o /out/$ABI/libffmpeg.so ffmpeg
  $STRIP -o /out/$ABI/libffprobe.so ffprobe
  cp /build/$ABI/ffconf.log /out/$ABI/configure.log
  echo "DONE $ABI"
done
