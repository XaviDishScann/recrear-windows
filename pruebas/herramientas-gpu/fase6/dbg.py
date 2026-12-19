import struct,sys
b=open(sys.argv[1],'rb').read()
e='>' if b[:2]==b'MM' else '<'
o=struct.unpack(e+'I',b[4:8])[0]
n=struct.unpack(e+'H',b[o:o+2])[0]
for i in range(n):
    p=o+2+12*i; t,ty,c,v=struct.unpack(e+'HHII',b[p:p+12]); print(t,ty,c,v, b[p+8:p+12].hex())
