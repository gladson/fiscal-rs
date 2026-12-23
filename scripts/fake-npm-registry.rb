require 'socket'
require 'json'
require 'base64'
require 'digest'
port_file, digest_file, count = ARGV
server = TCPServer.new('127.0.0.1', 0); File.write(port_file, server.addr[1])
count.to_i.times do
  s = server.accept; request = s.gets
  headers = {}; while (line = s.gets); break if line == "\r\n"; k,v=line.split(':',2); headers[k.downcase]=v.to_s.strip; end
  if request.start_with?('GET ')
    s.write("HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}")
    s.close
    redo
  end
  body = if headers['transfer-encoding'].to_s.include?('chunked')
    chunks = +''
    loop do
      size = s.gets.to_i(16); break if size == 0
      chunks << s.read(size); s.read(2)
    end
    chunks
  else
    s.read(headers.fetch('content-length').to_i)
  end
  raise 'not PUT' unless request.start_with?('PUT ')
  doc=JSON.parse(body); attachment=doc.fetch('_attachments').values.first; bytes=Base64.decode64(attachment.fetch('data'))
  File.open(digest_file,'a'){|f| f.puts Digest::SHA256.hexdigest(bytes)}
  s.write("HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}")
  s.close
end
server.close
