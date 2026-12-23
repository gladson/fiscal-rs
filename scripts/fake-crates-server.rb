require 'socket'
require 'digest'
require 'json'
port_file, digest_file, count = ARGV
server = TCPServer.new('127.0.0.1', 0)
File.write(port_file, server.addr[1])
count.to_i.times do
  socket = server.accept
  headers = {}
  request = socket.gets
  while (line = socket.gets)
    break if line == "\r\n"
    k, v = line.split(':', 2); headers[k.downcase] = v.to_s.strip
  end
  length = headers.fetch('content-length').to_i
  body = socket.read(length)
  raise 'wrong method' unless request.start_with?('PUT /api/v1/crates/new ')
  raise 'wrong content type' unless headers['content-type'] == 'application/octet-stream'
  raise 'missing accept' unless headers['accept'] == 'application/json'
  raise 'missing authorization' unless headers['authorization'] == 'Bearer test-token'
  meta_len = body.byteslice(0, 4).unpack1('V')
  metadata = body.byteslice(4, meta_len)
  raise 'invalid metadata' unless JSON.parse(metadata)['name']
  crate_len_offset = 4 + meta_len
  crate_len = body.byteslice(crate_len_offset, 4).unpack1('V')
  payload = body.byteslice(crate_len_offset + 4, crate_len)
  raise 'framing length mismatch' unless payload.bytesize == crate_len
  File.open(digest_file, 'a') { |f| f.puts Digest::SHA256.hexdigest(payload) }
  code = ENV.fetch('FAIL_CODE', '201')
  socket.write("HTTP/1.1 #{code} Test\r\nContent-Length: 2\r\n\r\n{}")
  socket.close
end
server.close
