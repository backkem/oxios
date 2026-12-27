A made-up person's folder of keys, for the tests: a root, an office for developers below it, a certificate for "Nobody" of the
team `NOBODY0000`, its key, and a profile for every app `org.oxios.*` on one device that does not exist. No phone trusts any of it, and
the key opens nothing. All of it was made by OpenSSL 3.5.4 (`openssl req`, `x509`, `cms -sign -nodetach`), so that what our own code reads
here is not of its own making.
