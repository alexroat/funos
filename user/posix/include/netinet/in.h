#ifndef CAPAX_NETINET_IN_H
#define CAPAX_NETINET_IN_H

#include <sys/socket.h>

typedef unsigned short in_port_t;
typedef unsigned int in_addr_t;

struct in_addr {
    in_addr_t s_addr;
};

struct sockaddr_in {
    sa_family_t sin_family;
    in_port_t sin_port;
    struct in_addr sin_addr;
    unsigned char sin_zero[8];
};

#define INADDR_ANY ((in_addr_t)0x00000000u)
#define INADDR_NONE ((in_addr_t)0xffffffffu)

in_port_t htons(in_port_t value);
in_port_t ntohs(in_port_t value);
in_addr_t htonl(in_addr_t value);
in_addr_t ntohl(in_addr_t value);

#endif
