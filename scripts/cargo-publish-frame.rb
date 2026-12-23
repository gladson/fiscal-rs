metadata, archive = ARGV
meta = File.binread(metadata)
crate = File.binread(archive)
STDOUT.write([meta.bytesize].pack('V'))
STDOUT.write(meta)
STDOUT.write([crate.bytesize].pack('V'))
STDOUT.write(crate)
