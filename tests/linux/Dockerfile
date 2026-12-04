# Wi-Live, on Linux, for real: built and unit-tested here, then its
# X11 capture and Cisco's OpenH264 encoder streamed over WebRTC from a virtual
# two-monitor X desktop to a Python WebRTC viewer that decodes the H.264.
# Built and run by tests/linux/run.sh.
FROM ubuntu:24.04
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends \
      ca-certificates curl build-essential pkg-config bzip2 \
      xvfb x11-utils x11-xserver-utils x11-apps dbus dbus-x11 pulseaudio pulseaudio-utils \
      python3 python3-venv python3-dev libavdevice-dev libavfilter-dev libopus-dev libvpx-dev libsrtp2-dev \
    && rm -rf /var/lib/apt/lists/*
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable \
    && /root/.cargo/bin/rustup component add clippy
# Every Python package pinned: an unpinned rebuild on 2026-12-04 pulled cryptography 51 and
# pyOpenSSL 26 under aiortc 1.9.0, and the viewer stopped receiving frames (the handshake).
RUN python3 -m venv /venv && /venv/bin/pip install -q aiortc==1.9.0 aioice==0.15.1 av==12.3.0 \
      cryptography==46.0.7 pyOpenSSL==25.3.0 cffi==2.1.1 pylibsrtp==1.1.0 pyee==16.1.0 google-crc32c==1.9.1 numpy==2.5.5
ENV PATH=/root/.cargo/bin:/venv/bin:$PATH
